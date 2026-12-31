//! Leitura de MDF-e 3.00 já emitido para os tipos usados na emissão.
//!
//! ```
//! # fn exemplo(xml: &str) -> Result<(), fiscal_core::FiscalError> {
//! let manifesto = fiscal_mdfe::parse_mdfe_xml(xml)?;
//! println!("{} saindo de {}", manifesto.access_key, manifesto.mdfe.ide.uf_ini);
//! # Ok(())
//! # }
//! ```

use fiscal_core::newtypes::Cents;
use fiscal_core::xml_parser::{ParsedProtocol, XmlNode};
use fiscal_core::{FiscalDateTime, FiscalError};
use serde::Serialize;

use crate::MDFE_MODEL;
use crate::types::*;

/// MDF-e lido de um XML.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ParsedMdfe {
    /// Manifesto nos tipos usados na emissão. Com `numeric_code` preenchido, emitir de novo dá a
    /// mesma chave de acesso.
    pub mdfe: MdfeBuildData,
    /// Chave de acesso de 44 posições, sem o prefixo `MDFe`.
    pub access_key: String,
    /// `DigestValue` da assinatura, em base64. A leitura não o confere.
    pub signature_digest: Option<String>,
    /// Conteúdo do QR Code (`infMDFeSupl/qrCodMDFe`).
    pub qr_code: Option<String>,
    /// Protocolo de autorização, no `<mdfeProc>`.
    pub protocol: Option<ParsedProtocol>,
    /// Versão do leiaute (`infMDFe/@versao`).
    pub version: String,
    /// Valor da carga, exato. Em `mdfe.tot` ele é ponto flutuante.
    pub v_carga: Cents,
    /// Peso ou volume da carga, com o texto do XML.
    pub q_carga: String,
}

/// Lê um MDF-e (modelo 58).
///
/// Aceita `<MDFe>` ou `<mdfeProc>`, com ou sem declaração XML e prefixo de namespace. A função
/// não valida contra o XSD nem confere a assinatura.
///
/// # Errors
///
/// - [`FiscalError::WrongDocument`] se a raiz não for `<MDFe>` nem `<mdfeProc>`, ou se o modelo
///   não for 58;
/// - [`FiscalError::MissingRequiredField`] se faltar um campo obrigatório do leiaute;
/// - [`FiscalError::XmlParsing`] se o XML for malformado ou um valor não couber no seu tipo.
pub fn parse_mdfe_xml(xml: &str) -> Result<ParsedMdfe, FiscalError> {
    let root = XmlNode::parse(xml)?;
    let mdfe = match root.name() {
        "MDFe" => &root,
        "mdfeProc" => root.required_child("MDFe")?,
        other => {
            return Err(FiscalError::WrongDocument(format!(
                "esperado <MDFe> ou <mdfeProc>, veio <{other}>"
            )));
        }
    };
    let inf = mdfe.required_child("infMDFe")?;
    let ide = inf.required_child("ide")?;
    let model = ide.required("mod")?;
    if model != MDFE_MODEL {
        return Err(FiscalError::WrongDocument(format!(
            "esperado o modelo 58, veio {model}"
        )));
    }
    let tot = inf.required_child("tot")?;
    let digest = ["Signature", "SignedInfo", "Reference", "DigestValue"];
    Ok(ParsedMdfe {
        access_key: access_key(inf)?,
        signature_digest: mdfe
            .path(&digest)
            .map(|n| n.text().split_ascii_whitespace().collect()),
        qr_code: mdfe
            .path(&["infMDFeSupl", "qrCodMDFe"])
            .map(|n| n.text().trim().to_owned()),
        protocol: root
            .path(&["protMDFe", "infProt"])
            .map(ParsedProtocol::from_inf_prot)
            .transpose()?,
        version: inf.attr("versao").unwrap_or_default().to_owned(),
        v_carga: tot.required_cents("vCarga")?,
        q_carga: tot.required("qCarga")?,
        mdfe: MdfeBuildData {
            ide: parse_ide(ide)?,
            emit: parse_emit(inf.required_child("emit")?)?,
            modal: parse_modal(inf.required_child("infModal")?)?,
            inf_doc: InfDoc {
                inf_mun_descarga: list(
                    inf.required_child("infDoc")?,
                    "infMunDescarga",
                    parse_municipality,
                )?,
            },
            seg: list(inf, "seg", parse_insurance)?,
            prod_pred: inf.child("prodPred").map(parse_prod_pred).transpose()?,
            tot: Tot {
                q_cte: tot.parse_value("qCTe")?,
                q_nfe: tot.parse_value("qNFe")?,
                q_mdfe: tot.parse_value("qMDFe")?,
                v_carga: required(tot, "vCarga")?,
                c_unid: tot.required("cUnid")?,
                q_carga: required(tot, "qCarga")?,
            },
            lacres: seals(inf, "lacres"),
            aut_xml: inf.children_named("autXML").filter_map(tax_id).collect(),
            inf_adic: inf.child("infAdic").map(|n| InfAdic {
                inf_ad_fisco: n.string("infAdFisco"),
                inf_cpl: n.string("infCpl"),
            }),
            inf_resp_tec: inf.child("infRespTec").map(parse_tech).transpose()?,
            inf_solic_nff: inf
                .child("infSolicNFF")
                .map(|n| {
                    Ok::<_, FiscalError>(InfSolicNff {
                        x_solic: n.required("xSolic")?,
                    })
                })
                .transpose()?,
            inf_paa: inf.child("infPAA").map(parse_paa).transpose()?,
            numeric_code: Some(ide.required("cMDF")?),
        },
    })
}

/// Tira a chave de `infMDFe/@Id`, que é `MDFe` seguido das 44 posições.
fn access_key(inf: &XmlNode) -> Result<String, FiscalError> {
    let id = inf.attr("Id").unwrap_or_default();
    id.strip_prefix("MDFe")
        .filter(|key| key.len() == 44 && key.bytes().all(|b| b.is_ascii_alphanumeric()))
        .map(str::to_owned)
        .ok_or_else(|| FiscalError::XmlParsing(format!("infMDFe/@Id: valor inválido \"{id}\"")))
}

fn missing(node: &XmlNode, name: &str) -> FiscalError {
    FiscalError::MissingRequiredField {
        field: format!("{}/{name}", node.name()),
    }
}

/// Campo obrigatório convertido para o tipo de destino.
fn required<T: std::str::FromStr>(node: &XmlNode, name: &str) -> Result<T, FiscalError> {
    node.parse_value(name)?.ok_or_else(|| missing(node, name))
}

/// Lê todas as ocorrências de um grupo.
fn list<T>(
    node: &XmlNode,
    name: &str,
    parse: impl Fn(&XmlNode) -> Result<T, FiscalError>,
) -> Result<Vec<T>, FiscalError> {
    node.children_named(name).map(parse).collect()
}

fn tax_id(node: &XmlNode) -> Option<String> {
    node.string("CNPJ").or_else(|| node.string("CPF"))
}

fn required_tax_id(node: &XmlNode) -> Result<String, FiscalError> {
    tax_id(node).ok_or_else(|| missing(node, "CNPJ"))
}

/// Números de lacre de um grupo que se repete.
fn seals(node: &XmlNode, name: &str) -> Vec<String> {
    node.children_named(name)
        .filter_map(|l| l.string("nLacre"))
        .collect()
}

fn parse_ide(ide: &XmlNode) -> Result<Ide, FiscalError> {
    Ok(Ide {
        c_uf: ide.required("cUF")?,
        tp_amb: ide.required("tpAmb")?,
        tp_emit: ide.required("tpEmit")?,
        tp_transp: ide.string("tpTransp"),
        serie: required(ide, "serie")?,
        n_mdf: required(ide, "nMDF")?,
        modal: ide.required("modal")?,
        dh_emi: required::<FiscalDateTime>(ide, "dhEmi")?,
        tp_emis: ide.required("tpEmis")?,
        proc_emi: ide.string("procEmi"),
        ver_proc: ide.string("verProc"),
        uf_ini: ide.required("UFIni")?,
        uf_fim: ide.required("UFFim")?,
        inf_mun_carrega: list(ide, "infMunCarrega", |m| {
            Ok(MunCarrega {
                c_mun: m.required("cMunCarrega")?,
                x_mun: m.required("xMunCarrega")?,
            })
        })?,
        inf_percurso: list(ide, "infPercurso", |p| p.required("UFPer"))?,
        dh_ini_viagem: ide.parse_value("dhIniViagem")?,
        ind_canal_verde: ide.string("indCanalVerde"),
        ind_carrega_posterior: ide.string("indCarregaPosterior"),
    })
}

fn parse_emit(emit: &XmlNode) -> Result<Emit, FiscalError> {
    let address = emit.required_child("enderEmit")?;
    Ok(Emit {
        tax_id: required_tax_id(emit)?,
        ie: emit.string("IE"),
        x_nome: emit.required("xNome")?,
        x_fant: emit.string("xFant"),
        ender_emit: EnderEmit {
            x_lgr: address.required("xLgr")?,
            nro: address.required("nro")?,
            x_cpl: address.string("xCpl"),
            x_bairro: address.required("xBairro")?,
            c_mun: address.required("cMun")?,
            x_mun: address.required("xMun")?,
            cep: address.string("CEP").unwrap_or_default(),
            uf: address.required("UF")?,
            fone: address.string("fone"),
            email: address.string("email"),
        },
    })
}

fn parse_modal(node: &XmlNode) -> Result<Modal, FiscalError> {
    let modal = node
        .children()
        .first()
        .ok_or_else(|| missing(node, "rodo"))?;
    Ok(match modal.name() {
        "rodo" => Modal::Rodo(parse_road(modal)?),
        "aereo" => Modal::Aereo(Aereo {
            nac: modal.required("nac")?,
            matr: modal.required("matr")?,
            n_voo: modal.required("nVoo")?,
            c_aer_emb: modal.required("cAerEmb")?,
            c_aer_des: modal.required("cAerDes")?,
            d_voo: modal.required("dVoo")?,
        }),
        "aquav" => Modal::Aquav(parse_water(modal)?),
        "ferrov" => Modal::Ferrov(parse_rail(modal)?),
        other => {
            return Err(FiscalError::XmlParsing(format!(
                "infModal: modal desconhecido <{other}>"
            )));
        }
    })
}

fn parse_water(node: &XmlNode) -> Result<Aquav, FiscalError> {
    Ok(Aquav {
        irin: node.required("irin")?,
        tp_emb: node.required("tpEmb")?,
        c_embar: node.required("cEmbar")?,
        x_embar: node.required("xEmbar")?,
        n_viag: node.required("nViag")?,
        c_prt_emb: node.required("cPrtEmb")?,
        c_prt_dest: node.required("cPrtDest")?,
        prt_trans: node.string("prtTrans"),
        tp_nav: node.string("tpNav"),
        inf_term_carreg: list(node, "infTermCarreg", |t| {
            Ok(TermCarreg {
                c_term_carreg: t.required("cTermCarreg")?,
                x_term_carreg: t.required("xTermCarreg")?,
            })
        })?,
        inf_term_descarreg: list(node, "infTermDescarreg", |t| {
            Ok(TermDescarreg {
                c_term_descarreg: t.required("cTermDescarreg")?,
                x_term_descarreg: t.required("xTermDescarreg")?,
            })
        })?,
        inf_emb_comb: list(node, "infEmbComb", |e| {
            Ok(EmbComb {
                c_emb_comb: e.required("cEmbComb")?,
                x_balsa: e.string("xBalsa").unwrap_or_default(),
            })
        })?,
        inf_unid_carga_vazia: list(node, "infUnidCargaVazia", |u| {
            Ok(UnidCargaVazia {
                id_unid_carga_vazia: u.required("idUnidCargaVazia")?,
                tp_unid_carga_vazia: u.required("tpUnidCargaVazia")?,
            })
        })?,
        inf_unid_transp_vazia: list(node, "infUnidTranspVazia", |u| {
            Ok(UnidTranspVazia {
                id_unid_transp_vazia: u.required("idUnidTranspVazia")?,
                tp_unid_transp_vazia: u.required("tpUnidTranspVazia")?,
            })
        })?,
        mmsi: node.string("MMSI"),
    })
}

fn parse_rail(node: &XmlNode) -> Result<Ferrov, FiscalError> {
    let trem = node.required_child("trem")?;
    Ok(Ferrov {
        trem: Trem {
            x_pref: trem.required("xPref")?,
            dh_trem: trem.string("dhTrem"),
            x_ori: trem.required("xOri")?,
            x_dest: trem.required("xDest")?,
            q_vag: trem.required("qVag")?,
        },
        vag: list(node, "vag", |v| {
            Ok(Vag {
                peso_bc: v.required("pesoBC")?,
                peso_r: v.required("pesoR")?,
                tp_vag: v.string("tpVag"),
                serie: v.required("serie")?,
                n_vag: v.required("nVag")?,
                n_seq: v.string("nSeq"),
                tu: v.required("TU")?,
            })
        })?,
    })
}

fn parse_road(node: &XmlNode) -> Result<Rodo, FiscalError> {
    let truck = node.required_child("veicTracao")?;
    Ok(Rodo {
        inf_antt: node.child("infANTT").map(parse_antt).transpose()?,
        veic_tracao: VeicTracao {
            c_int: truck.string("cInt"),
            placa: truck.required("placa")?,
            renavam: truck.string("RENAVAM"),
            tara: required(truck, "tara")?,
            cap_kg: truck.parse_value("capKG")?,
            cap_m3: truck.parse_value("capM3")?,
            prop: truck.child("prop").map(parse_owner).transpose()?,
            condutor: list(truck, "condutor", |c| {
                Ok(Condutor {
                    x_nome: c.required("xNome")?,
                    cpf: c.required("CPF")?,
                })
            })?,
            tp_rod: truck.required("tpRod")?,
            tp_car: truck.required("tpCar")?,
            uf: truck.string("UF"),
        },
        veic_reboque: list(node, "veicReboque", |v| {
            Ok(VeicReboque {
                c_int: v.string("cInt"),
                placa: v.required("placa")?,
                renavam: v.string("RENAVAM"),
                tara: required(v, "tara")?,
                cap_kg: required(v, "capKG")?,
                cap_m3: v.parse_value("capM3")?,
                prop: v.child("prop").map(parse_owner).transpose()?,
                tp_car: v.required("tpCar")?,
                uf: v.string("UF"),
            })
        })?,
        cod_ag_porto: node.string("codAgPorto"),
        lac_rodo: seals(node, "lacRodo"),
    })
}

fn parse_owner(prop: &XmlNode) -> Result<Prop, FiscalError> {
    Ok(Prop {
        tax_id: required_tax_id(prop)?,
        rntrc: prop.required("RNTRC")?,
        x_nome: prop.required("xNome")?,
        ie_uf: prop.string("IE").zip(prop.string("UF")),
        tp_prop: prop.required("tpProp")?,
    })
}

fn parse_antt(node: &XmlNode) -> Result<InfAntt, FiscalError> {
    Ok(InfAntt {
        rntrc: node.string("RNTRC"),
        inf_ciot: list(node, "infCIOT", |c| {
            Ok(InfCiot {
                ciot: c.string("CIOT").unwrap_or_default(),
                tax_id: required_tax_id(c)?,
            })
        })?,
        vale_ped: node.child("valePed").map(parse_toll).transpose()?,
        inf_contratante: list(node, "infContratante", |c| {
            Ok(InfContratante {
                x_nome: c.string("xNome"),
                doc: parse_party(c)?,
                inf_contrato: c
                    .child("infContrato")
                    .map(|i| {
                        Ok::<_, FiscalError>(InfContrato {
                            nro_contrato: i.required("NroContrato")?,
                            v_contrato_global: i.required("vContratoGlobal")?,
                        })
                    })
                    .transpose()?,
            })
        })?,
        inf_pag: list(node, "infPag", parse_payment)?,
    })
}

fn parse_toll(node: &XmlNode) -> Result<ValePed, FiscalError> {
    Ok(ValePed {
        disp: list(node, "disp", |d| {
            Ok(ValePedDisp {
                cnpj_forn: d.required("CNPJForn")?,
                tax_id_pg: d.string("CNPJPg").or_else(|| d.string("CPFPg")),
                n_compra: d.string("nCompra"),
                v_vale_ped: d.required("vValePed")?,
                tp_vale_ped: d.string("tpValePed"),
            })
        })?,
        categ_comb_veic: node.string("categCombVeic"),
    })
}

fn parse_party(node: &XmlNode) -> Result<DocParticipante, FiscalError> {
    let cnpj = node.string("CNPJ").map(DocParticipante::Cnpj);
    cnpj.or_else(|| node.string("CPF").map(DocParticipante::Cpf))
        .or_else(|| {
            node.string("idEstrangeiro")
                .map(DocParticipante::IdEstrangeiro)
        })
        .ok_or_else(|| missing(node, "CNPJ"))
}

fn parse_payment(node: &XmlNode) -> Result<InfPag, FiscalError> {
    Ok(InfPag {
        x_nome: node.string("xNome"),
        doc: parse_party(node)?,
        comp: list(node, "Comp", |c| {
            Ok(CompPag {
                tp_comp: c.required("tpComp")?,
                v_comp: c.required("vComp")?,
                x_comp: c.string("xComp"),
            })
        })?,
        v_contrato: node.required("vContrato")?,
        ind_alto_desemp: node.string("indAltoDesemp"),
        ind_pag: node.required("indPag")?,
        v_adiant: node.string("vAdiant"),
        ind_antecipa_adiant: node.string("indAntecipaAdiant"),
        inf_prazo: list(node, "infPrazo", |p| {
            Ok(InfPrazo {
                n_parcela: p.required("nParcela")?,
                d_venc: p.required("dVenc")?,
                v_parcela: p.required("vParcela")?,
            })
        })?,
        tp_antecip: node.string("tpAntecip"),
        inf_banc: parse_bank(node.required_child("infBanc")?)?,
    })
}

fn parse_bank(node: &XmlNode) -> Result<InfBanc, FiscalError> {
    if let Some(pix) = node.string("PIX") {
        return Ok(InfBanc::Pix { pix });
    }
    if let Some(cnpj_ipef) = node.string("CNPJIPEF") {
        return Ok(InfBanc::Ipef { cnpj_ipef });
    }
    Ok(InfBanc::Banco {
        cod_banco: node.required("codBanco")?,
        cod_agencia: node.required("codAgencia")?,
    })
}

fn parse_municipality(node: &XmlNode) -> Result<MunDescarga, FiscalError> {
    Ok(MunDescarga {
        c_mun: node.required("cMunDescarga")?,
        x_mun: node.required("xMunDescarga")?,
        inf_nfe: list(node, "infNFe", |n| {
            Ok(InfNfe {
                ch_nfe: n.required("chNFe")?,
                seg_cod_barra: n.string("SegCodBarra"),
                ind_reentrega: n.string("indReentrega"),
                inf_unid_transp: list(n, "infUnidTransp", parse_transport_unit)?,
                peri: list(n, "peri", parse_hazard)?,
            })
        })?,
        inf_cte: list(node, "infCTe", parse_cte)?,
        inf_mdfe: list(node, "infMDFeTransp", |n| {
            Ok(InfMdfeTransp {
                ch_mdfe: n.required("chMDFe")?,
                ind_reentrega: n.string("indReentrega"),
                inf_unid_transp: list(n, "infUnidTransp", parse_transport_unit)?,
                peri: list(n, "peri", parse_hazard)?,
            })
        })?,
    })
}

fn parse_cte(node: &XmlNode) -> Result<InfCte, FiscalError> {
    Ok(InfCte {
        ch_cte: node.required("chCTe")?,
        seg_cod_barra: node.string("SegCodBarra"),
        ind_reentrega: node.string("indReentrega"),
        inf_unid_transp: list(node, "infUnidTransp", parse_transport_unit)?,
        peri: list(node, "peri", parse_hazard)?,
        inf_entrega_parcial: node
            .child("infEntregaParcial")
            .map(|e| {
                Ok::<_, FiscalError>(InfEntregaParcial {
                    qtd_total: e.required("qtdTotal")?,
                    qtd_parcial: e.required("qtdParcial")?,
                })
            })
            .transpose()?,
        prestacao_parcial: node
            .string("indPrestacaoParcial")
            .map(|ind_prestacao_parcial| {
                Ok::<_, FiscalError>(PrestacaoParcial {
                    ind_prestacao_parcial,
                    ch_nfe: list(node, "infNFePrestParcial", |n| n.required("chNFe"))?,
                })
            })
            .transpose()?,
    })
}

fn parse_transport_unit(node: &XmlNode) -> Result<UnidTransp, FiscalError> {
    Ok(UnidTransp {
        tp_unid_transp: node.required("tpUnidTransp")?,
        id_unid_transp: node.required("idUnidTransp")?,
        lac_unid_transp: seals(node, "lacUnidTransp"),
        inf_unid_carga: list(node, "infUnidCarga", |u| {
            Ok(UnidCarga {
                tp_unid_carga: u.required("tpUnidCarga")?,
                id_unid_carga: u.required("idUnidCarga")?,
                lac_unid_carga: seals(u, "lacUnidCarga"),
                qtd_rat: u.string("qtdRat"),
            })
        })?,
        qtd_rat: node.string("qtdRat"),
    })
}

fn parse_hazard(node: &XmlNode) -> Result<Peri, FiscalError> {
    Ok(Peri {
        n_onu: node.required("nONU")?,
        x_nome_ae: node.string("xNomeAE"),
        x_cla_risco: node.string("xClaRisco"),
        gr_emb: node.string("grEmb"),
        q_tot_prod: node.required("qTotProd")?,
        q_vol_tipo: node.string("qVolTipo"),
    })
}

fn parse_insurance(node: &XmlNode) -> Result<Seg, FiscalError> {
    let resp = node.required_child("infResp")?;
    Ok(Seg {
        inf_resp: SegInfResp {
            resp_seg: resp.required("respSeg")?,
            tax_id: tax_id(resp),
        },
        inf_seg: node
            .child("infSeg")
            .map(|s| {
                Ok::<_, FiscalError>(SegInfSeg {
                    x_seg: s.required("xSeg")?,
                    cnpj: s.required("CNPJ")?,
                })
            })
            .transpose()?,
        n_apol: node.string("nApol"),
        n_aver: node
            .children_named("nAver")
            .map(|n| n.text().to_owned())
            .collect(),
    })
}

fn parse_prod_pred(node: &XmlNode) -> Result<ProdPred, FiscalError> {
    let place = |lot: &XmlNode, name: &str| {
        let place = lot.required_child(name)?;
        Ok::<_, FiscalError>(match place.string("CEP") {
            Some(cep) => LocalLotacao::Cep { cep },
            None => LocalLotacao::Coordenadas {
                latitude: place.required("latitude")?,
                longitude: place.required("longitude")?,
            },
        })
    };
    Ok(ProdPred {
        tp_carga: node.required("tpCarga")?,
        x_prod: node.required("xProd")?,
        c_ean: node.string("cEAN"),
        ncm: node.string("NCM"),
        inf_lotacao: node
            .child("infLotacao")
            .map(|lot| {
                Ok::<_, FiscalError>(InfLotacao {
                    inf_local_carrega: place(lot, "infLocalCarrega")?,
                    inf_local_descarrega: place(lot, "infLocalDescarrega")?,
                })
            })
            .transpose()?,
    })
}

fn parse_tech(node: &XmlNode) -> Result<InfRespTec, FiscalError> {
    Ok(InfRespTec {
        cnpj: node.required("CNPJ")?,
        x_contato: node.required("xContato")?,
        email: node.required("email")?,
        fone: node.required("fone")?,
        id_csrt: node.string("idCSRT"),
        hash_csrt: node.string("hashCSRT"),
    })
}

fn parse_paa(node: &XmlNode) -> Result<InfPaa, FiscalError> {
    let signature = node.required_child("PAASignature")?;
    let key = signature.required_child("RSAKeyValue")?;
    Ok(InfPaa {
        cnpj_paa: node.required("CNPJPAA")?,
        paa_signature: PaaSignature {
            signature_value: signature.required("SignatureValue")?,
            rsa_key_value: RsaKeyValue {
                modulus: key.required("Modulus")?,
                exponent: key.required("Exponent")?,
            },
        },
    })
}
