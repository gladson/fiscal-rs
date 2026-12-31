//! INI de MDF-e 3.00 para [`MdfeBuildData`], e INI de eventos para [`MdfeEvento`](fiscal_mdfe::MdfeEvento).
//!
//! ## Seções
//!
//! | Grupo | Seções |
//! |---|---|
//! | Cabeçalho | `ide`, `CARR001`, `perc001`, `emit`, `autXML01`, `infAdic`, `infRespTec` |
//! | Rodoviário | `Rodo`, `infANTT`, `infCIOT001`, `valePed`, `disp001`, `infContratante001`, `infPag001`, `Comp001001`, `infPrazo001001`, `infBanc001`, `veicTracao`, `moto001`, `reboque01`, `lacRodo001` |
//! | Outros modais | `aereo`, `aquav`, `infTermCarreg001`, `infTermDescarreg001`, `infEmbComb001`, `infUnidCargaVazia001`, `infUnidTranspVazia001`, `ferrov`, `vag001` |
//! | Documentos | `DESC001`, `infCTe001001`, `infNFe001001`, `infMDFeTransp001001` e, por documento, `peri`, `infEntregaParcial`, `infNFePrestParcial`, `infUnidTransp`, `lacUnidTransp`, `infUnidCarga`, `lacUnidCarga` |
//! | Carga | `seg001`, `aver001001`, `prodPred`, `infLocalCarrega`, `infLocalDescarrega`, `tot`, `lacres001` |
//!
//! Cada seção leva os índices das seções a que pertence, com três dígitos por nível:
//! `[infCTe002001]` é o primeiro CT-e do segundo município de descarga.

mod documentos;
mod evento;
mod modal;

use fiscal_core::FiscalOffset;
use fiscal_mdfe::build_mdfe_xml;
use fiscal_mdfe::types::{
    Emit, EnderEmit, Ide, InfAdic, InfDoc, InfLotacao, InfRespTec, LocalLotacao, MdfeBuildData,
    MunCarrega, ProdPred, Seg, SegInfResp, SegInfSeg, Tot,
};

use crate::IniError;
use crate::parser::{Documento, Secao, fuso_da_uf};

pub use evento::parse_mdfe_evento_ini;

/// Lê o INI de um MDF-e.
///
/// # Errors
///
/// Devolve [`IniError`] para erro de sintaxe, seção ou chave não reconhecida, valor inválido,
/// campo obrigatório ausente e recusa do montador oficial.
pub fn parse_mdfe_ini(texto: &str) -> Result<MdfeBuildData, IniError> {
    ler(texto).map(|(dados, _)| dados)
}

/// Lê o INI e devolve o XML sem assinatura, pelo montador oficial.
///
/// # Errors
///
/// Os mesmos de [`parse_mdfe_ini`].
pub fn mdfe_ini_to_xml(texto: &str) -> Result<String, IniError> {
    ler(texto).map(|(_, xml)| xml)
}

fn ler(texto: &str) -> Result<(MdfeBuildData, String), IniError> {
    let doc = Documento::ler(texto)?;
    if let Some(s) = doc.secao("infMDFe") {
        s.codigo("versao", &["3.00"])?;
    }
    let secao = doc.exige_secao("ide")?;
    let emit = ler_emitente(doc.exige_secao("emit")?)?;
    let ide = ler_ide(&doc, secao, fuso_da_uf(&emit.ender_emit.uf))?;
    let dados = MdfeBuildData {
        modal: modal::ler(&doc, secao, &ide.modal)?,
        numeric_code: ler_codigo_numerico(secao)?,
        ide,
        emit,
        inf_doc: InfDoc {
            inf_mun_descarga: documentos::ler(&doc)?,
        },
        seg: ler_seguros(&doc)?,
        prod_pred: ler_produto_predominante(&doc)?,
        tot: ler_totais(doc.exige_secao("tot")?)?,
        lacres: lista(&doc, "lacres", &[], "nLacre")?,
        aut_xml: ler_autorizados(&doc)?,
        inf_adic: ler_informacoes(&doc),
        inf_resp_tec: ler_responsavel_tecnico(&doc)?,
        inf_solic_nff: None,
        inf_paa: None,
    };
    doc.conferir_uso()?;
    conferir_totais(&doc, &dados)?;
    let xml = build_mdfe_xml(&dados).map_err(|e| {
        IniError::da_secao("infMDFe", 0, format!("o montador oficial recusou: {e}"))
    })?;
    conferir_digito(secao, &xml)?;
    Ok((dados, xml))
}

/// Um texto por seção indexada, como `[lacres001] nLacre=...`.
fn lista(doc: &Documento, nome: &str, pais: &[u32], chave: &str) -> Result<Vec<String>, IniError> {
    doc.indexadas(nome, pais)?
        .into_iter()
        .map(|(_, s)| s.exige_texto(chave))
        .collect()
}

fn valor(s: &Secao, chave: &str) -> Result<Option<String>, IniError> {
    s.decimal(chave, 2, 2)
}

fn exige_valor(s: &Secao, chave: &str) -> Result<String, IniError> {
    s.exige_decimal(chave, 2, 2)
}

fn ler_ide(doc: &Documento, s: &Secao, fuso: FiscalOffset) -> Result<Ide, IniError> {
    s.codigo("mod", &["58"])?;
    let mut inf_mun_carrega = Vec::new();
    for (_, c) in doc.indexadas("CARR", &[])? {
        inf_mun_carrega.push(MunCarrega {
            c_mun: c.exige_texto("cMunCarrega")?,
            x_mun: c.exige_texto("xMunCarrega")?,
        });
    }
    if inf_mun_carrega.is_empty() {
        let motivo = "o MDF-e precisa de ao menos um município de carregamento";
        return Err(IniError::da_secao("CARR001", 0, motivo));
    }
    Ok(Ide {
        c_uf: s.exige_texto("cUF")?,
        tp_amb: s.exigir("tpAmb", s.codigo("tpAmb", &["1", "2"])?)?,
        tp_emit: s.exigir("tpEmit", s.codigo("tpEmit", &["1", "2", "3"])?)?,
        tp_transp: s.codigo("tpTransp", &["1", "2", "3"])?,
        serie: s.exigir("serie", s.inteiro("serie")?)?,
        n_mdf: s.exigir("nMDF", s.inteiro("nMDF")?)?,
        modal: s
            .ler("modal", |v| {
                let modal = v.trim_start_matches('0');
                if matches!(modal, "1" | "2" | "3" | "4") {
                    Ok(modal.to_owned())
                } else {
                    Err("modal deve ser 1, 2, 3 ou 4")
                }
            })
            .and_then(|m| s.exigir("modal", m))?,
        dh_emi: s.exige_data_hora("dhEmi", fuso)?,
        tp_emis: s.exigir("tpEmis", s.codigo("tpEmis", &["1", "2", "3"])?)?,
        proc_emi: s.texto("procEmi"),
        ver_proc: s.texto("verProc"),
        uf_ini: s.exige_texto("UFIni")?,
        uf_fim: s.exige_texto("UFFim")?,
        inf_mun_carrega,
        inf_percurso: lista(doc, "perc", &[], "UFPer")?,
        dh_ini_viagem: s.data_hora("dhIniViagem", fuso)?,
        ind_canal_verde: s.codigo("indCanalVerde", &["1"])?,
        ind_carrega_posterior: s.codigo("indCarregaPosterior", &["1"])?,
    })
}

fn ler_codigo_numerico(s: &Secao) -> Result<Option<String>, IniError> {
    s.texto("cDV");
    s.ler("cMDF", |v| {
        if v.len() <= 8 && v.bytes().all(|b| b.is_ascii_digit()) {
            Ok(format!("{v:0>8}"))
        } else {
            Err("o código numérico tem até 8 dígitos")
        }
    })
}

/// O dígito verificador sai da chave de acesso; o informado precisa ser o mesmo.
fn conferir_digito(s: &Secao, xml: &str) -> Result<(), IniError> {
    let Some(chave) = s.chave("cDV") else {
        return Ok(());
    };
    let gerado = xml
        .split_once("<cDV>")
        .and_then(|(_, resto)| resto.get(..1))
        .unwrap_or_default();
    if chave.valor() == gerado {
        Ok(())
    } else {
        let motivo = format!("o dígito verificador da chave de acesso é {gerado}");
        Err(s.erro_na(chave, motivo))
    }
}

fn ler_emitente(s: &Secao) -> Result<Emit, IniError> {
    let unico = s.cpf_cnpj("CNPJCPF")?;
    let cnpj = s.cnpj("CNPJ")?;
    let cpf = s.cpf("CPF")?;
    if [&unico, &cnpj, &cpf].into_iter().flatten().count() > 1 {
        return Err(s.erro("informe um só documento entre CNPJCPF, CNPJ e CPF"));
    }
    Ok(Emit {
        tax_id: s.exigir("CNPJCPF", unico.or(cnpj).or(cpf))?,
        ie: s.compacto("IE"),
        x_nome: s.exige_texto("xNome")?,
        x_fant: s.texto("xFant"),
        ender_emit: EnderEmit {
            x_lgr: s.exige_texto("xLgr")?,
            nro: s.exige_texto("nro")?,
            x_cpl: s.texto("xCpl"),
            x_bairro: s.exige_texto("xBairro")?,
            c_mun: s.exige_texto("cMun")?,
            x_mun: s.exige_texto("xMun")?,
            cep: s.exigir("CEP", s.compacto("CEP"))?,
            uf: s.exige_texto("UF")?,
            fone: s.compacto("fone"),
            email: s.texto("email"),
        },
    })
}

fn ler_seguros(doc: &Documento) -> Result<Vec<Seg>, IniError> {
    let mut seguros = Vec::new();
    for (n, s) in doc.indexadas("seg", &[])? {
        let seguradora = match (s.texto("xSeg"), s.cnpj("CNPJ")?) {
            (Some(x_seg), Some(cnpj)) => Some(SegInfSeg { x_seg, cnpj }),
            (None, None) => None,
            _ => return Err(s.erro("xSeg e CNPJ da seguradora precisam vir juntos")),
        };
        seguros.push(Seg {
            inf_resp: SegInfResp {
                resp_seg: s.exigir("respSeg", s.codigo("respSeg", &["1", "2"])?)?,
                tax_id: s.cpf_cnpj("CNPJCPF")?,
            },
            inf_seg: seguradora,
            n_apol: s.texto("nApol"),
            n_aver: lista(doc, "aver", &[n], "nAver")?,
        });
    }
    Ok(seguros)
}

fn ler_produto_predominante(doc: &Documento) -> Result<Option<ProdPred>, IniError> {
    let Some(s) = doc.secao("prodPred").filter(|s| !s.vazia()) else {
        return Ok(None);
    };
    let carrega = doc.secao("infLocalCarrega").filter(|s| !s.vazia());
    let descarrega = doc.secao("infLocalDescarrega").filter(|s| !s.vazia());
    let inf_lotacao = match (carrega, descarrega) {
        (Some(c), Some(d)) => Some(InfLotacao {
            inf_local_carrega: ler_local(c)?,
            inf_local_descarrega: ler_local(d)?,
        }),
        (None, None) => None,
        _ => {
            let motivo = "infLocalCarrega e infLocalDescarrega precisam vir juntas";
            return Err(s.erro(motivo));
        }
    };
    Ok(Some(ProdPred {
        tp_carga: s.exige_texto("tpCarga")?,
        x_prod: s.exige_texto("xProd")?,
        c_ean: s.texto("cEAN"),
        ncm: s.compacto("NCM"),
        inf_lotacao,
    }))
}

fn ler_local(s: &Secao) -> Result<LocalLotacao, IniError> {
    match (s.compacto("CEP"), s.texto("latitude"), s.texto("longitude")) {
        (Some(cep), None, None) => Ok(LocalLotacao::Cep { cep }),
        (None, Some(latitude), Some(longitude)) => Ok(LocalLotacao::Coordenadas {
            latitude,
            longitude,
        }),
        _ => Err(s.erro("informe o CEP ou o par latitude e longitude")),
    }
}

fn ler_totais(s: &Secao) -> Result<Tot, IniError> {
    Ok(Tot {
        q_cte: s.inteiro("qCTe")?,
        q_nfe: s.inteiro("qNFe")?,
        q_mdfe: s.inteiro("qMDFe")?,
        v_carga: s.exigir("vCarga", s.quantidade("vCarga", 2)?)?,
        c_unid: s.exigir("cUnid", s.codigo("cUnid", &["01", "02"])?)?,
        q_carga: s.exigir("qCarga", s.quantidade("qCarga", 4)?)?,
    })
}

/// As quantidades de documentos informadas precisam bater com os documentos do arquivo.
fn conferir_totais(doc: &Documento, dados: &MdfeBuildData) -> Result<(), IniError> {
    let contar = |f: fn(&fiscal_mdfe::types::MunDescarga) -> usize| {
        dados.inf_doc.inf_mun_descarga.iter().map(f).sum::<usize>()
    };
    let s = doc.exige_secao("tot")?;
    for (chave, informado, contado) in [
        ("qCTe", dados.tot.q_cte, contar(|m| m.inf_cte.len())),
        ("qNFe", dados.tot.q_nfe, contar(|m| m.inf_nfe.len())),
        ("qMDFe", dados.tot.q_mdfe, contar(|m| m.inf_mdfe.len())),
    ] {
        if informado.unwrap_or(0) as usize != contado {
            let motivo = format!("o arquivo tem {contado} documentos deste tipo");
            return Err(s.erro_em(chave, motivo));
        }
    }
    Ok(())
}

fn ler_autorizados(doc: &Documento) -> Result<Vec<String>, IniError> {
    let secoes = doc.indexadas("autXML", &[])?;
    if let Some((_, s)) = secoes.get(10) {
        return Err(s.erro("o leiaute aceita no máximo 10 ocorrências"));
    }
    secoes
        .into_iter()
        .map(|(_, s)| s.exigir("CNPJCPF", s.cpf_cnpj("CNPJCPF")?))
        .collect()
}

fn ler_informacoes(doc: &Documento) -> Option<InfAdic> {
    let s = doc.secao("infAdic").filter(|s| !s.vazia())?;
    Some(InfAdic {
        inf_ad_fisco: s.texto("infAdFisco"),
        inf_cpl: s.texto("infCpl"),
    })
}

fn ler_responsavel_tecnico(doc: &Documento) -> Result<Option<InfRespTec>, IniError> {
    let Some(s) = doc.secao("infRespTec").filter(|s| !s.vazia()) else {
        return Ok(None);
    };
    Ok(Some(InfRespTec {
        cnpj: s.exigir("CNPJ", s.cnpj("CNPJ")?)?,
        x_contato: s.exige_texto("xContato")?,
        email: s.exige_texto("email")?,
        fone: s.exigir("fone", s.compacto("fone"))?,
        id_csrt: s.texto("idCSRT"),
        hash_csrt: s.texto("hashCSRT"),
    }))
}
