//! Grupo `det`: produto, tributos clássicos e informações do item.

use super::node::XmlNode;
use super::reforma;
use crate::FiscalError;
use crate::newtypes::{Cents, Rate, Rate4};
use crate::tax_issqn::IssqnData;
use crate::tax_pis_cofins_ipi::{CofinsStData, PisStData};
use crate::types::{
    AdiData, ArmaData, BemCapitalUsado, CideData, CombData, DFeReferenciadoData, DetExportData,
    DiData, EncerranteData, GCredData, ImpostoDevolData, InvoiceItemData, MedData, ObsField,
    ObsItemData, OrigCombData, RastroData, VeicProdData,
};

pub(super) fn item_number(det: &XmlNode) -> Result<u32, FiscalError> {
    let text = det.attr("nItem").ok_or_else(|| det.missing("@nItem"))?;
    text.trim().parse().map_err(|_| det.invalid("@nItem", text))
}

/// `SEM GTIN` e campo vazio são a mesma coisa para a emissão: item sem código de barras.
fn gtin(prod: &XmlNode, name: &str) -> Option<String> {
    prod.string(name)
        .filter(|v| !v.is_empty() && v != "SEM GTIN")
}

pub(super) fn parse_item(det: &XmlNode) -> Result<InvoiceItemData, FiscalError> {
    let prod = det.required_child("prod")?;
    let mut item = InvoiceItemData::new(
        item_number(det)?,
        prod.required("cProd")?,
        prod.required("xProd")?,
        prod.required("NCM")?,
        prod.required("CFOP")?,
        prod.required("uCom")?,
        prod.quantity("qCom")?.ok_or_else(|| prod.missing("qCom"))?,
        prod.rounded_cents("vUnCom")?
            .ok_or_else(|| prod.missing("vUnCom"))?,
        prod.required_cents("vProd")?,
        "",
        Rate(0),
        Cents(0),
        "",
        "",
    );
    read_prod(&mut item, prod)?;
    read_trade(&mut item, prod)?;
    read_specific(&mut item, prod)?;
    if let Some(imposto) = det.child("imposto") {
        read_taxes(&mut item, imposto)?;
    }
    read_extras(&mut item, det)?;
    Ok(item)
}

fn read_prod(item: &mut InvoiceItemData, prod: &XmlNode) -> Result<(), FiscalError> {
    item.c_ean = gtin(prod, "cEAN");
    item.c_barra = prod.string("cBarra");
    item.c_ean_trib = gtin(prod, "cEANTrib");
    item.c_barra_trib = prod.string("cBarraTrib");
    item.nve = prod
        .children_named("NVE")
        .map(|n| n.text().to_owned())
        .collect();
    item.cest = prod.string("CEST");
    item.cest_ind_escala = prod.string("indEscala");
    item.cest_cnpj_fab = prod.string("CNPJFab");
    item.c_benef = prod.string("cBenef");
    item.tp_cred_pres_ibs_zfm = prod.string("tpCredPresIBSZFM");
    item.g_cred = prod
        .children_named("gCred")
        .map(|g| {
            Ok(GCredData {
                c_cred_presumido: g.required("cCredPresumido")?,
                p_cred_presumido: g.rate4("pCredPresumido")?.unwrap_or(Rate4(0)),
                v_cred_presumido: g.cents("vCredPresumido")?,
            })
        })
        .collect::<Result<_, FiscalError>>()?;
    item.extipi = prod.string("EXTIPI");
    item.taxable_unit = prod.string("uTrib");
    item.taxable_quantity = prod.quantity("qTrib")?;
    item.taxable_unit_price = prod.rounded_cents("vUnTrib")?;
    item.v_frete = prod.cents("vFrete")?;
    item.v_seg = prod.cents("vSeg")?;
    item.v_desc = prod.cents("vDesc")?;
    item.v_outro = prod.cents("vOutro")?;
    item.ind_tot = prod.parse_value("indTot")?;
    match prod.value("indBemMovelUsado") {
        None => {}
        Some("1") => item.ind_bem_movel_usado = Some(true),
        Some("2") => item.bem_capital_usado = Some(BemCapitalUsado::Venda),
        Some("3") => item.bem_capital_usado = Some(BemCapitalUsado::Revenda),
        Some(other) => return Err(prod.invalid("indBemMovelUsado", other)),
    }
    item.x_ped = prod.string("xPed");
    item.n_item_ped = prod.string("nItemPed");
    item.n_fci = prod.string("nFCI");
    reforma::read_prod(item, prod)
}

/// Importação e exportação.
fn read_trade(item: &mut InvoiceItemData, prod: &XmlNode) -> Result<(), FiscalError> {
    let imports = prod
        .children_named("DI")
        .map(import_declaration)
        .collect::<Result<Vec<_>, _>>()?;
    item.di = (!imports.is_empty()).then_some(imports);
    let exports = prod
        .children_named("detExport")
        .map(|d| {
            let direct = d.child("exportInd");
            let field = |name: &str| direct.and_then(|e| e.string(name));
            Ok(DetExportData {
                n_draw: d.string("nDraw"),
                n_re: field("nRE"),
                ch_nfe: field("chNFe"),
                q_export: direct.map(|e| e.quantity("qExport")).transpose()?.flatten(),
            })
        })
        .collect::<Result<Vec<_>, FiscalError>>()?;
    item.det_export = (!exports.is_empty()).then_some(exports);
    Ok(())
}

fn import_declaration(di: &XmlNode) -> Result<DiData, FiscalError> {
    let adi = di
        .children_named("adi")
        .map(|a| {
            Ok(AdiData {
                n_adicao: a.string("nAdicao"),
                n_seq_adic: a.required("nSeqAdic")?,
                c_fabricante: a.required("cFabricante")?,
                v_desc_di: a.cents("vDescDI")?,
                n_draw: a.string("nDraw"),
            })
        })
        .collect::<Result<_, FiscalError>>()?;
    Ok(DiData {
        n_di: di.required("nDI")?,
        d_di: di.required("dDI")?,
        x_loc_desemb: di.required("xLocDesemb")?,
        uf_desemb: di.required("UFDesemb")?,
        d_desemb: di.required("dDesemb")?,
        tp_via_transp: di.required("tpViaTransp")?,
        v_afrmm: di.cents("vAFRMM")?,
        tp_intermedio: di.required("tpIntermedio")?,
        cnpj: di.string("CNPJ"),
        cpf: di.string("CPF"),
        uf_terceiro: di.string("UFTerceiro"),
        c_exportador: di.required("cExportador")?,
        adi,
    })
}

/// Detalhamento específico: lote, veículo, medicamento, arma, combustível e papel imune.
fn read_specific(item: &mut InvoiceItemData, prod: &XmlNode) -> Result<(), FiscalError> {
    let lots = prod
        .children_named("rastro")
        .map(|r| {
            Ok(RastroData {
                n_lote: r.required("nLote")?,
                q_lote: r.quantity("qLote")?.ok_or_else(|| r.missing("qLote"))?,
                d_fab: r.required("dFab")?,
                d_val: r.required("dVal")?,
                c_agreg: r.string("cAgreg"),
            })
        })
        .collect::<Result<Vec<_>, FiscalError>>()?;
    item.rastro = (!lots.is_empty()).then_some(lots);
    item.veic_prod = prod.child("veicProd").map(vehicle).transpose()?;
    item.med = prod
        .child("med")
        .map(|m| {
            Ok::<_, FiscalError>(MedData {
                c_prod_anvisa: m.string("cProdANVISA"),
                x_motivo_isencao: m.string("xMotivoIsencao"),
                v_pmc: m.required_cents("vPMC")?,
            })
        })
        .transpose()?;
    let weapons = prod
        .children_named("arma")
        .map(|a| {
            Ok(ArmaData {
                tp_arma: a.required("tpArma")?,
                n_serie: a.required("nSerie")?,
                n_cano: a.required("nCano")?,
                descr: a.required("descr")?,
            })
        })
        .collect::<Result<Vec<_>, FiscalError>>()?;
    item.arma = (!weapons.is_empty()).then_some(weapons);
    item.comb = prod.child("comb").map(fuel).transpose()?;
    item.n_recopi = prod.string("nRECOPI");
    Ok(())
}

fn vehicle(v: &XmlNode) -> Result<VeicProdData, FiscalError> {
    Ok(VeicProdData {
        tp_op: v.required("tpOp")?,
        chassi: v.required("chassi")?,
        c_cor: v.required("cCor")?,
        x_cor: v.required("xCor")?,
        pot: v.required("pot")?,
        cilin: v.required("cilin")?,
        peso_l: v.required("pesoL")?,
        peso_b: v.required("pesoB")?,
        n_serie: v.required("nSerie")?,
        tp_comb: v.required("tpComb")?,
        n_motor: v.required("nMotor")?,
        cmt: v.required("CMT")?,
        dist: v.required("dist")?,
        ano_mod: v.required("anoMod")?,
        ano_fab: v.required("anoFab")?,
        tp_pint: v.required("tpPint")?,
        tp_veic: v.required("tpVeic")?,
        esp_veic: v.required("espVeic")?,
        vin: v.required("VIN")?,
        cond_veic: v.required("condVeic")?,
        c_mod: v.required("cMod")?,
        c_cor_denatran: v.required("cCorDENATRAN")?,
        lota: v.required("lota")?,
        tp_rest: v.required("tpRest")?,
    })
}

fn fuel(c: &XmlNode) -> Result<CombData, FiscalError> {
    let origins = c
        .children_named("origComb")
        .map(|o| {
            Ok(OrigCombData {
                ind_import: o.required("indImport")?,
                c_uf_orig: o.required("cUFOrig")?,
                p_orig: o.required("pOrig")?,
            })
        })
        .collect::<Result<Vec<_>, FiscalError>>()?;
    let cide = c.child("CIDE").map(|d| {
        Ok::<_, FiscalError>(CideData {
            q_bc_prod: d.required("qBCProd")?,
            v_aliq_prod: d.required("vAliqProd")?,
            v_cide: d.required("vCIDE")?,
        })
    });
    let encerrante = c.child("encerrante").map(|e| {
        Ok::<_, FiscalError>(EncerranteData {
            n_bico: e.required("nBico")?,
            n_bomba: e.string("nBomba"),
            n_tanque: e.required("nTanque")?,
            v_enc_ini: e.required("vEncIni")?,
            v_enc_fin: e.required("vEncFin")?,
        })
    });
    Ok(CombData {
        c_prod_anp: c.required("cProdANP")?,
        desc_anp: c.required("descANP")?,
        p_glp: c.string("pGLP"),
        p_gn_n: c.string("pGNn"),
        p_gn_i: c.string("pGNi"),
        v_part: c.string("vPart"),
        codif: c.string("CODIF"),
        q_temp: c.string("qTemp"),
        uf_cons: c.required("UFCons")?,
        cide: cide.transpose()?,
        encerrante: encerrante.transpose()?,
        p_bio: c.string("pBio"),
        orig_comb: (!origins.is_empty()).then_some(origins),
    })
}

fn read_taxes(item: &mut InvoiceItemData, imposto: &XmlNode) -> Result<(), FiscalError> {
    item.v_tot_trib = imposto.cents("vTotTrib")?;
    let icms = imposto.child("ICMS").and_then(|i| i.children().first());
    match icms {
        Some(group) if group.name() == "ICMSPrevistoPagtoAntecip" => {
            item.v_icms_previsto = group.cents("vICMSPrevisto")?;
        }
        Some(group) => read_icms(item, group)?,
        None => {}
    }
    if let Some(ipi) = imposto.child("IPI") {
        read_ipi(item, ipi)?;
    }
    if let Some(ii) = imposto.child("II") {
        item.ii_v_bc = ii.cents("vBC")?;
        item.ii_v_desp_adu = ii.cents("vDespAdu")?;
        item.ii_v_ii = ii.cents("vII")?;
        item.ii_v_iof = ii.cents("vIOF")?;
    }
    item.issqn = imposto.child("ISSQN").map(issqn).transpose()?;
    read_contributions(item, imposto)?;
    let classic = ["ICMS", "ISSQN", "PIS", "PISST", "COFINS", "COFINSST"];
    item.so_ibs_cbs = !classic.iter().any(|name| imposto.child(name).is_some());
    reforma::read_taxes(item, imposto)
}

fn read_icms(item: &mut InvoiceItemData, icms: &XmlNode) -> Result<(), FiscalError> {
    item.orig = icms.string("orig");
    item.icms_cst = icms
        .string("CST")
        .or_else(|| icms.string("CSOSN"))
        .ok_or_else(|| icms.missing("CST"))?;
    item.icms_rate = icms.rate("pICMS")?.unwrap_or(Rate(0));
    item.icms_amount = icms.cents("vICMS")?.unwrap_or(Cents(0));
    // Sem `icms_v_bc`, a emissão usa o valor do produto.
    item.icms_v_bc = icms.cents("vBC")?.filter(|base| *base != item.total_price);
    item.icms_mod_bc = icms.parse_value("modBC")?;
    item.icms_red_bc = icms.rate("pRedBC")?;
    item.icms_mod_bc_st = icms.parse_value("modBCST")?;
    item.icms_p_mva_st = icms.rate("pMVAST")?;
    item.icms_red_bc_st = icms.rate("pRedBCST")?;
    item.icms_v_bc_st = icms.cents("vBCST")?;
    item.icms_p_icms_st = icms.rate("pICMSST")?;
    item.icms_v_icms_st = icms.cents("vICMSST")?;
    item.icms_v_icms_deson = icms.cents("vICMSDeson")?;
    item.icms_mot_des_icms = icms.parse_value("motDesICMS")?;
    item.icms_p_fcp = icms.rate("pFCP")?;
    item.icms_v_fcp = icms.cents("vFCP")?;
    item.icms_v_bc_fcp = icms.cents("vBCFCP")?;
    item.icms_p_fcp_st = icms.rate("pFCPST")?;
    item.icms_v_fcp_st = icms.cents("vFCPST")?;
    item.icms_v_bc_fcp_st = icms.cents("vBCFCPST")?;
    item.icms_p_cred_sn = icms.rate("pCredSN")?;
    item.icms_v_cred_icms_sn = icms.cents("vCredICMSSN")?;
    item.icms_v_icms_substituto = icms.cents("vICMSSubstituto")?;
    item.icms_ind_deduz_deson = icms.string("indDeduzDeson");
    Ok(())
}

fn read_ipi(item: &mut InvoiceItemData, ipi: &XmlNode) -> Result<(), FiscalError> {
    let group = ipi
        .child("IPITrib")
        .or_else(|| ipi.child("IPINT"))
        .ok_or_else(|| ipi.missing("IPITrib"))?;
    item.ipi_c_enq = ipi.string("cEnq");
    item.ipi_cst = Some(group.required("CST")?);
    item.ipi_v_bc = group.cents("vBC")?;
    item.ipi_p_ipi = group.rate("pIPI")?;
    item.ipi_v_ipi = group.cents("vIPI")?;
    item.ipi_q_unid = group.ten_thousandths("qUnid")?;
    item.ipi_v_unid = group.ten_thousandths("vUnid")?;
    Ok(())
}

fn read_contributions(item: &mut InvoiceItemData, imposto: &XmlNode) -> Result<(), FiscalError> {
    if let Some(pis) = imposto.child("PIS").and_then(|p| p.children().first()) {
        item.pis_cst = pis.required("CST")?;
        item.pis_v_bc = pis.cents("vBC")?;
        item.pis_p_pis = pis.rate4("pPIS")?;
        item.pis_v_pis = pis.cents("vPIS")?;
        item.pis_q_bc_prod = pis.ten_thousandths("qBCProd")?;
        item.pis_v_aliq_prod = pis.ten_thousandths("vAliqProd")?;
    }
    if let Some(cofins) = imposto.child("COFINS").and_then(|c| c.children().first()) {
        item.cofins_cst = cofins.required("CST")?;
        item.cofins_v_bc = cofins.cents("vBC")?;
        item.cofins_p_cofins = cofins.rate4("pCOFINS")?;
        item.cofins_v_cofins = cofins.cents("vCOFINS")?;
        item.cofins_q_bc_prod = cofins.ten_thousandths("qBCProd")?;
        item.cofins_v_aliq_prod = cofins.ten_thousandths("vAliqProd")?;
    }
    if let Some(st) = imposto.child("PISST") {
        item.pis_st = Some(PisStData {
            v_bc: st.cents("vBC")?,
            p_pis: st.rate4("pPIS")?,
            q_bc_prod: st.ten_thousandths("qBCProd")?,
            v_aliq_prod: st.ten_thousandths("vAliqProd")?,
            v_pis: st.required_cents("vPIS")?,
            ind_soma_pis_st: st.parse_value("indSomaPISST")?,
        });
    }
    if let Some(st) = imposto.child("COFINSST") {
        item.cofins_st = Some(CofinsStData {
            v_bc: st.cents("vBC")?,
            p_cofins: st.rate4("pCOFINS")?,
            q_bc_prod: st.ten_thousandths("qBCProd")?,
            v_aliq_prod: st.ten_thousandths("vAliqProd")?,
            v_cofins: st.required_cents("vCOFINS")?,
            ind_soma_cofins_st: st.parse_value("indSomaCOFINSST")?,
        });
    }
    Ok(())
}

fn issqn(node: &XmlNode) -> Result<IssqnData, FiscalError> {
    let cents = |name: &str| Ok::<_, FiscalError>(node.cents(name)?.map(|c| c.0));
    Ok(IssqnData {
        v_bc: node.required_cents("vBC")?.0,
        v_aliq: node.rate("vAliq")?.ok_or_else(|| node.missing("vAliq"))?.0,
        v_issqn: node.required_cents("vISSQN")?.0,
        c_mun_fg: node.required("cMunFG")?,
        c_list_serv: node.required("cListServ")?,
        v_deducao: cents("vDeducao")?,
        v_outro: cents("vOutro")?,
        v_desc_incond: cents("vDescIncond")?,
        v_desc_cond: cents("vDescCond")?,
        v_iss_ret: cents("vISSRet")?,
        ind_iss: node.string("indISS"),
        c_servico: node.string("cServico"),
        c_mun: node.string("cMun"),
        c_pais: node.string("cPais"),
        n_processo: node.string("nProcesso"),
        ind_incentivo: node.string("indIncentivo"),
    })
}

/// Grupos de `det` fora de `prod` e `imposto`.
fn read_extras(item: &mut InvoiceItemData, det: &XmlNode) -> Result<(), FiscalError> {
    item.imposto_devol = det
        .child("impostoDevol")
        .map(|d| {
            Ok::<_, FiscalError>(ImpostoDevolData {
                p_devol: d.rate("pDevol")?.ok_or_else(|| d.missing("pDevol"))?,
                v_ipi_devol: d.required_child("IPI")?.required_cents("vIPIDevol")?,
            })
        })
        .transpose()?;
    item.inf_ad_prod = det.string("infAdProd");
    item.obs_item = det
        .child("obsItem")
        .map(|o| {
            Ok::<_, FiscalError>(ObsItemData {
                obs_cont: o.child("obsCont").map(observation).transpose()?,
                obs_fisco: o.child("obsFisco").map(observation).transpose()?,
            })
        })
        .transpose()?;
    let mut referenced = det
        .children_named("DFeReferenciado")
        .map(|d| {
            Ok(DFeReferenciadoData {
                chave_acesso: d.required("chaveAcesso")?,
                n_item: d.string("nItem"),
                ind_ref_perda: d.string("indRefPerda"),
            })
        })
        .collect::<Result<Vec<_>, FiscalError>>()?
        .into_iter();
    item.dfe_referenciado = referenced.next();
    item.dfe_referenciados = referenced.collect();
    item.v_item = det.cents("vItem")?;
    item.pag_antecipado = det
        .child("gPagAntecipado")
        .map(reforma::pag_antecipado_item);
    Ok(())
}

fn observation(node: &XmlNode) -> Result<ObsField, FiscalError> {
    Ok(ObsField {
        x_campo: node
            .attr("xCampo")
            .ok_or_else(|| node.missing("@xCampo"))?
            .to_owned(),
        x_texto: node.required("xTexto")?,
    })
}
