//! ICMS, IPI, II, PIS, COFINS e ISSQN do item.

use fiscal_core::newtypes::{Cents, Rate};
use fiscal_core::tax_issqn::IssqnData;
use fiscal_core::tax_pis_cofins_ipi::{CofinsStData, PisStData};
use fiscal_core::types::{InvoiceBuildData, InvoiceItemData, TaxRegime};

use super::Leitura;
use super::conferencia::Passo::{Item, Tag};
use crate::IniError;
use crate::parser::Secao;

pub(super) fn ler(
    l: &mut Leitura<'_>,
    produto: &Secao,
    nota: &InvoiceBuildData,
    item: &mut InvoiceItemData,
    n: u32,
) -> Result<(), IniError> {
    let normal = nota.issuer.tax_regime == TaxRegime::Normal;
    let icms = l.doc.do_indice("ICMS", &[n])?;
    let issqn = l.doc.do_indice("ISSQN", &[n])?;
    let pis = l.doc.do_indice("PIS", &[n])?;
    let pis_st = l.doc.do_indice("PISST", &[n])?;
    let cofins = l.doc.do_indice("COFINS", &[n])?;
    let cofins_st = l.doc.do_indice("COFINSST", &[n])?;

    // Notas de crédito e de débito só de IBS e CBS não levam ICMS, PIS nem COFINS.
    let sem_tributos = [icms, issqn, pis, pis_st, cofins, cofins_st]
        .iter()
        .all(Option::is_none);
    if sem_tributos && matches!(nota.purpose_code, Some(5 | 6)) {
        item.so_ibs_cbs = true;
    } else {
        match (icms, issqn) {
            (Some(s), None) => {
                l.conferencia.incluir(s, &[Item(n), Tag("ICMS")]);
                ler_icms(s, item, normal)?;
            }
            (None, Some(s)) => {
                l.conferencia.incluir(s, &[Item(n), Tag("ISSQN")]);
                item.issqn = Some(ler_issqn(s)?);
            }
            (Some(_), Some(s)) => {
                return Err(s.erro("ISSQN e ICMS não podem ir no mesmo item"));
            }
            (None, None) => {
                return Err(produto.erro(format!("item sem [ICMS{n:03}] nem [ISSQN{n:03}]")));
            }
        }
        match (pis, pis_st) {
            (Some(s), None) => {
                l.conferencia.incluir(s, &[Item(n), Tag("PIS")]);
                ler_pis(s, item)?;
            }
            (None, Some(s)) => {
                l.conferencia.incluir(s, &[Item(n), Tag("PISST")]);
                item.pis_st = Some(ler_pis_st(s)?);
            }
            (Some(_), Some(s)) => {
                let motivo = "o montador oficial leva só um entre PIS e PISST por item";
                return Err(s.erro(motivo));
            }
            (None, None) => return Err(produto.erro(format!("item sem [PIS{n:03}]"))),
        }
        match (cofins, cofins_st) {
            (Some(s), None) => {
                l.conferencia.incluir(s, &[Item(n), Tag("COFINS")]);
                ler_cofins(s, item)?;
            }
            (None, Some(s)) => {
                l.conferencia.incluir(s, &[Item(n), Tag("COFINSST")]);
                item.cofins_st = Some(ler_cofins_st(s)?);
            }
            (Some(_), Some(s)) => {
                let motivo = "o montador oficial leva só um entre COFINS e COFINSST por item";
                return Err(s.erro(motivo));
            }
            (None, None) => return Err(produto.erro(format!("item sem [COFINS{n:03}]"))),
        }
    }
    if let Some(s) = l.doc.do_indice("IPI", &[n])? {
        l.conferencia.incluir(s, &[Item(n), Tag("IPI")]);
        ler_ipi(s, item)?;
    }
    if let Some(s) = l.doc.do_indice("II", &[n])? {
        l.conferencia.incluir(s, &[Item(n), Tag("II")]);
        item.ii_v_bc = Some(s.exige_centavos("vBC")?);
        item.ii_v_desp_adu = Some(s.exige_centavos("vDespAdu")?);
        item.ii_v_ii = Some(s.exige_centavos("vII")?);
        item.ii_v_iof = Some(s.exige_centavos("vIOF")?);
    }
    Ok(())
}

fn exigir_presentes(s: &Secao, chaves: &[&str]) -> Result<(), IniError> {
    for chave in chaves {
        s.exige_texto(chave)?;
    }
    Ok(())
}

fn ler_icms(s: &Secao, item: &mut InvoiceItemData, normal: bool) -> Result<(), IniError> {
    let (chave, outra) = if normal {
        ("CST", "CSOSN")
    } else {
        ("CSOSN", "CST")
    };
    if let Some(c) = s.chave(outra) {
        return Err(s.erro_na(c, format!("o CRT do emitente pede {chave}")));
    }
    let cst = s.exige_texto(chave)?;
    // O montador sempre emite estes campos nestes códigos; sem eles no arquivo, sairiam
    // com um valor que ninguém informou.
    let emitidos: &[&str] = match cst.as_str() {
        "00" | "10" | "70" => &["modBC", "vBC", "pICMS", "vICMS"],
        "20" => &["modBC", "vBC", "pICMS", "vICMS", "pRedBC"],
        "51" | "90" | "900" => &["vBC", "pICMS", "vICMS"],
        _ => &[],
    };
    exigir_presentes(s, emitidos)?;
    item.icms_cst = cst;
    item.orig = Some(s.exige_texto("orig")?);
    item.icms_mod_bc = s.inteiro("modBC")?;
    // O montador usa o vProd como base; o valor informado é conferido com o XML.
    s.centavos("vBC")?;
    if let Some(taxa) = s.taxa("pICMS")? {
        item.icms_rate = taxa;
    }
    if let Some(valor) = s.centavos("vICMS")? {
        item.icms_amount = valor;
    }
    item.icms_red_bc = match item.icms_cst.as_str() {
        "20" | "70" => s.taxa("pRedBC")?,
        _ => s.taxa_nao_zero("pRedBC")?,
    };
    item.icms_mod_bc_st = s.inteiro("modBCST")?;
    item.icms_p_mva_st = s.taxa_nao_zero("pMVAST")?;
    item.icms_red_bc_st = s.taxa_nao_zero("pRedBCST")?;
    item.icms_v_bc_st = s.centavos("vBCST")?;
    item.icms_p_icms_st = s.taxa("pICMSST")?;
    item.icms_v_icms_st = s.centavos("vICMSST")?;
    item.icms_v_icms_deson = s.centavos_nao_zero("vICMSDeson")?;
    item.icms_mot_des_icms = s.inteiro("motDesICMS")?;
    item.icms_ind_deduz_deson = s.codigo("indDeduzDeson", &["0", "1"])?;
    (item.icms_v_bc_fcp, item.icms_p_fcp, item.icms_v_fcp) = ler_fcp(s, "vBCFCP", "pFCP", "vFCP")?;
    (
        item.icms_v_bc_fcp_st,
        item.icms_p_fcp_st,
        item.icms_v_fcp_st,
    ) = ler_fcp(s, "vBCFCPST", "pFCPST", "vFCPST")?;
    item.icms_p_cred_sn = s.taxa("pCredSN")?;
    item.icms_v_cred_icms_sn = s.centavos("vCredICMSSN")?;
    item.icms_v_icms_substituto = s.centavos_nao_zero("vICMSSubstituto")?;
    Ok(())
}

type Fcp = (Option<Cents>, Option<Rate>, Option<Cents>);

/// Base, percentual e valor do FCP. O leiaute não aceita percentual zerado, então o grupo
/// zerado equivale a não informado.
fn ler_fcp(s: &Secao, base: &str, taxa: &str, valor: &str) -> Result<Fcp, IniError> {
    Ok(match s.taxa_nao_zero(taxa)? {
        Some(p) => (s.centavos(base)?, Some(p), s.centavos(valor)?),
        None => (
            s.centavos_nao_zero(base)?,
            None,
            s.centavos_nao_zero(valor)?,
        ),
    })
}

fn ler_issqn(s: &Secao) -> Result<IssqnData, IniError> {
    let centavos = |chave| Ok::<_, IniError>(s.centavos_nao_zero(chave)?.map(|c| c.0));
    let mut iss = IssqnData::new(
        s.exige_centavos("vBC")?.0,
        s.exigir("vAliq", s.escalado("vAliq", 2)?)?,
        s.exige_centavos("vISSQN")?.0,
        s.exige_texto("cMunFG")?,
        s.exige_texto("cListServ")?,
    );
    iss.v_deducao = centavos("vDeducao")?;
    iss.v_outro = centavos("vOutro")?;
    iss.v_desc_incond = centavos("vDescIncond")?;
    iss.v_desc_cond = centavos("vDescCond")?;
    iss.v_iss_ret = centavos("vISSRet")?;
    iss.ind_iss = Some(s.exige_texto("indISS")?);
    iss.c_servico = s.texto("cServico");
    iss.c_mun = s.texto("cMun");
    iss.c_pais = s.texto("cPais");
    iss.n_processo = s.texto("nProcesso");
    iss.ind_incentivo = Some(s.exige_texto("indIncentivo")?);
    Ok(iss)
}

/// Campos que o CST do PIS ou da COFINS não pode omitir.
fn exigir_da_contribuicao(s: &Secao, cst: &str, taxa: &str, valor: &str) -> Result<(), IniError> {
    match cst {
        "01" | "02" => exigir_presentes(s, &["vBC", taxa, valor]),
        "03" => exigir_presentes(s, &["qBCProd", "vAliqProd", valor]),
        _ => Ok(()),
    }
}

fn ler_pis(s: &Secao, item: &mut InvoiceItemData) -> Result<(), IniError> {
    item.pis_cst = s.exige_texto("CST")?;
    exigir_da_contribuicao(s, &item.pis_cst, "pPIS", "vPIS")?;
    item.pis_v_bc = s.centavos("vBC")?;
    item.pis_p_pis = s.taxa4("pPIS")?;
    item.pis_v_pis = s.centavos("vPIS")?;
    item.pis_q_bc_prod = s.escalado("qBCProd", 4)?;
    item.pis_v_aliq_prod = s.escalado("vAliqProd", 4)?;
    Ok(())
}

fn ler_cofins(s: &Secao, item: &mut InvoiceItemData) -> Result<(), IniError> {
    item.cofins_cst = s.exige_texto("CST")?;
    exigir_da_contribuicao(s, &item.cofins_cst, "pCOFINS", "vCOFINS")?;
    item.cofins_v_bc = s.centavos("vBC")?;
    item.cofins_p_cofins = s.taxa4("pCOFINS")?;
    item.cofins_v_cofins = s.centavos("vCOFINS")?;
    item.cofins_q_bc_prod = s.escalado("qBCProd", 4)?;
    item.cofins_v_aliq_prod = s.escalado("vAliqProd", 4)?;
    Ok(())
}

fn ler_pis_st(s: &Secao) -> Result<PisStData, IniError> {
    let mut st = PisStData::new(s.exige_centavos("vPIS")?);
    st.v_bc = s.centavos("vBC")?;
    st.p_pis = s.taxa4("pPIS")?;
    st.q_bc_prod = s.escalado("qBCProd", 4)?;
    st.v_aliq_prod = s.escalado("vAliqProd", 4)?;
    st.ind_soma_pis_st = s.inteiro("indSomaPISST")?;
    Ok(st)
}

fn ler_cofins_st(s: &Secao) -> Result<CofinsStData, IniError> {
    let mut st = CofinsStData::new(s.exige_centavos("vCOFINS")?);
    st.v_bc = s.centavos("vBC")?;
    st.p_cofins = s.taxa4("pCOFINS")?;
    st.q_bc_prod = s.escalado("qBCProd", 4)?;
    st.v_aliq_prod = s.escalado("vAliqProd", 4)?;
    st.ind_soma_cofins_st = s.inteiro("indSomaCOFINSST")?;
    Ok(st)
}

fn ler_ipi(s: &Secao, item: &mut InvoiceItemData) -> Result<(), IniError> {
    let cst = s.exige_texto("CST")?;
    if matches!(cst.as_str(), "00" | "49" | "50" | "99") {
        s.exige_texto("vIPI")?;
        if s.chave("qUnid").is_some() || s.chave("vUnid").is_some() {
            exigir_presentes(s, &["qUnid", "vUnid"])?;
        } else {
            exigir_presentes(s, &["vBC", "pIPI"])?;
        }
    }
    item.ipi_cst = Some(cst);
    item.ipi_c_enq = Some(s.exige_texto("cEnq")?);
    item.ipi_v_bc = s.centavos("vBC")?;
    item.ipi_p_ipi = s.taxa("pIPI")?;
    item.ipi_v_ipi = s.centavos("vIPI")?;
    item.ipi_q_unid = s.escalado("qUnid", 4)?;
    item.ipi_v_unid = s.escalado("vUnid", 4)?;
    Ok(())
}
