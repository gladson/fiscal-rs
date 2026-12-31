//! Imposto Seletivo, IBS e CBS do item e dos totais.

use fiscal_core::tax_ibs_cbs::{
    GAjusteCompetData, GAlcZfmCbsData, GCbsData, GCredPresIbsZfmData, GCredPresOperData,
    GDevTribData, GDifData, GEstornoCredData, GIbsCbsData, GIbsCbsMonoData, GIbsCredPresData,
    GIbsMunData, GIbsUfData, GRedBcData, GRedData, GTransfCredData, GTribCompraGovData,
    GTribRegularData, GTribSnData, GTributoSnData, IbsCbsData, IbsCbsTotData, IsTotData,
};
use fiscal_core::tax_is::IsData;
use fiscal_core::types::{InvoiceBuildData, InvoiceItemData};

use super::Leitura;
use super::conferencia::Passo::{Item, Tag};
use crate::IniError;
use crate::parser::Secao;

fn valor(s: &Secao, chave: &str) -> Result<Option<String>, IniError> {
    s.decimal(chave, 2, 2)
}

fn exige_valor(s: &Secao, chave: &str) -> Result<String, IniError> {
    s.exige_decimal(chave, 2, 2)
}

fn exige_taxa(s: &Secao, chave: &str) -> Result<String, IniError> {
    s.exige_decimal(chave, 2, 4)
}

/// Se alguma das chaves veio com valor.
fn tem(s: &Secao, chaves: &[&str]) -> bool {
    chaves.iter().any(|nome| {
        s.chaves()
            .iter()
            .any(|c| c.nome().eq_ignore_ascii_case(nome) && !c.valor().is_empty())
    })
}

pub(super) fn ler_item(
    l: &mut Leitura<'_>,
    item: &mut InvoiceItemData,
    n: u32,
) -> Result<(), IniError> {
    if let Some(s) = l.doc.do_indice("IS", &[n])? {
        l.conferencia.incluir(s, &[Item(n), Tag("IS")]);
        // O montador ainda grava esta tag, que o XSD atual não tem mais.
        if s.chave("pISEspec").is_some() {
            return Err(s.erro_em("pISEspec", "o leiaute atual não tem este campo"));
        }
        let mut is = IsData::new(
            s.exige_texto("CSTIS")?,
            s.exige_texto("cClassTribIS")?,
            exige_valor(s, "vIS")?,
        );
        is.v_bc_is = valor(s, "vBCIS")?;
        is.p_is = s.decimal("pIS", 2, 4)?;
        is.u_trib = s.texto("uTrib");
        is.q_trib = s.decimal("qTrib", 4, 4)?;
        item.is_data = Some(is);
    }
    let Some(s) = l.doc.do_indice("IBSCBS", &[n])? else {
        return Ok(());
    };
    let raiz = [Item(n), Tag("IBSCBS")];
    l.conferencia.incluir(s, &raiz);
    let mut dados = IbsCbsData::new(s.exige_texto("CST")?, s.exige_texto("cClassTrib")?);
    dados.ind_doacao = s.logico("indDoacao")?.unwrap_or(false);
    dados.g_ibs_cbs = ler_ad_valorem(l, n)?;
    dados.g_trib_regular = ler_trib_regular(l, n)?;
    dados.g_trib_compra_gov = ler_trib_compra_gov(l, n)?;
    dados.g_ibs_cbs_mono = ler_mono(l, n)?;
    dados.g_cred_pres_oper = ler_credito_presumido(l, n)?;
    if let Some(s) = grupo(l, n, "gTransfCred")? {
        let mut g = GTransfCredData::new(exige_valor(s, "vIBS")?, exige_valor(s, "vCBS")?);
        g.compet_apur = s.texto("competApur");
        dados.g_transf_cred = Some(g);
    }
    if let Some(s) = grupo(l, n, "gCredPresIBSZFM")? {
        let mut g = GCredPresIbsZfmData::new(
            s.exige_texto("tpCredPresIBSZFM")?,
            exige_valor(s, "vCredPresIBSZFM")?,
        );
        g.compet_apur = s.texto("competApur");
        dados.g_cred_pres_ibs_zfm = Some(g);
    }
    if let Some(s) = grupo(l, n, "gAjusteCompet")? {
        dados.g_ajuste_compet = Some(GAjusteCompetData::new(
            s.exige_texto("competApur")?,
            exige_valor(s, "vIBS")?,
            exige_valor(s, "vCBS")?,
        ));
    }
    if let Some(s) = grupo(l, n, "gEstornoCred")? {
        let mut g = GEstornoCredData::new(
            exige_valor(s, "vIBSEstCred")?,
            exige_valor(s, "vCBSEstCred")?,
        );
        g.d_perda = s.data("dPerda")?;
        dados.g_estorno_cred = Some(g);
    }
    let ibs_sn = grupo(l, n, "gIBSSN")?;
    if let Some(s) = grupo(l, n, "gCBSSN")? {
        let mut g = GTribSnData::new(GTributoSnData::new(
            exige_taxa(s, "pCBSSN")?,
            exige_valor(s, "vCBSSN")?,
        ));
        if let Some(s) = ibs_sn {
            g.g_ibs_sn = Some(GTributoSnData::new(
                exige_taxa(s, "pIBSSN")?,
                exige_valor(s, "vIBSSN")?,
            ));
        }
        dados.g_trib_sn = Some(g);
    } else if let Some(s) = ibs_sn {
        return Err(s.erro(format!("exige também a seção [gCBSSN{n:03}]")));
    }
    item.ibs_cbs = Some(dados);
    Ok(())
}

/// Subgrupo do `IBSCBS` do item, já incluído na conferência.
fn grupo<'d>(
    l: &mut Leitura<'d>,
    n: u32,
    nome: &'static str,
) -> Result<Option<&'d Secao>, IniError> {
    let achada = l.doc.do_indice(nome, &[n])?.filter(|s| !s.vazia());
    if let Some(s) = achada {
        l.conferencia
            .incluir(s, &[Item(n), Tag("IBSCBS"), Tag(nome)]);
    }
    Ok(achada)
}

fn ler_ad_valorem(l: &mut Leitura<'_>, n: u32) -> Result<Option<GIbsCbsData>, IniError> {
    let base = grupo(l, n, "gIBSCBS")?;
    let uf = grupo(l, n, "gIBSUF")?;
    let mun = grupo(l, n, "gIBSMun")?;
    let cbs = grupo(l, n, "gCBS")?;
    let zfm = grupo(l, n, "gALCZFMCBS")?;
    if [base, uf, mun, cbs, zfm].iter().all(Option::is_none) {
        return Ok(None);
    }
    let exigir = |secao: Option<&_>, nome: &str| {
        secao.map(|_| ()).ok_or_else(|| {
            IniError::da_secao(format!("{nome}{n:03}"), 0, "seção obrigatória ausente")
        })
    };
    exigir(base, "gIBSCBS")?;
    exigir(uf, "gIBSUF")?;
    exigir(mun, "gIBSMun")?;
    exigir(cbs, "gCBS")?;
    let (Some(base), Some(uf), Some(mun), Some(cbs)) = (base, uf, mun, cbs) else {
        return Ok(None);
    };

    let mut g_uf = GIbsUfData::new(exige_taxa(uf, "pIBSUF")?, exige_valor(uf, "vIBSUF")?);
    (g_uf.g_dif, g_uf.g_dev_trib, g_uf.g_red) = ler_ajustes(uf)?;
    let mut g_mun = GIbsMunData::new(exige_taxa(mun, "pIBSMun")?, exige_valor(mun, "vIBSMun")?);
    (g_mun.g_dif, g_mun.g_dev_trib, g_mun.g_red) = ler_ajustes(mun)?;
    let mut g_cbs = GCbsData::new(exige_taxa(cbs, "pCBS")?, exige_valor(cbs, "vCBS")?);
    (g_cbs.g_dif, g_cbs.g_dev_trib, g_cbs.g_red) = ler_ajustes(cbs)?;
    g_cbs.ind_transicao_408 = cbs.logico("indTransicao408")?.unwrap_or(false);
    if let Some(s) = zfm {
        let mut g = GAlcZfmCbsData::new(
            s.exige_texto("tpALCZFMCBS")?,
            exige_taxa(s, "pAliqEfetRegCBS")?,
            exige_valor(s, "vTribRegCBS")?,
        );
        g.n_proc_suframa = s.texto("nProcSuframa");
        g_cbs.g_alc_zfm_cbs = Some(g);
    }
    let mut dados = GIbsCbsData::new(exige_valor(base, "vBC")?, g_uf, g_mun, g_cbs);
    dados.v_ibs = valor(base, "vIBS")?;
    if tem(base, &["vRedBCIBS", "vRedBCCBS"]) {
        let mut reducao = GRedBcData::new();
        reducao.v_red_bc_ibs = valor(base, "vRedBCIBS")?;
        reducao.v_red_bc_cbs = valor(base, "vRedBCCBS")?;
        dados.g_red_bc = Some(reducao);
    }
    Ok(Some(dados))
}

type Ajustes = (Option<GDifData>, Option<GDevTribData>, Option<GRedData>);

/// Diferimento, devolução e redução, comuns a IBS da UF, IBS do município e CBS.
fn ler_ajustes(s: &Secao) -> Result<Ajustes, IniError> {
    let diferimento = tem(s, &["pDif", "vDif"])
        .then(|| {
            Ok(GDifData::new(
                exige_taxa(s, "pDif")?,
                exige_valor(s, "vDif")?,
            ))
        })
        .transpose()?;
    let devolucao = tem(s, &["pDevTrib", "vDevTrib"])
        .then(|| {
            let mut g = GDevTribData::new(exige_valor(s, "vDevTrib")?);
            g.p_dev_trib = s.decimal("pDevTrib", 2, 4)?;
            Ok(g)
        })
        .transpose()?;
    let reducao = tem(s, &["pRedAliq", "pAliqEfet"])
        .then(|| {
            Ok(GRedData::new(
                exige_taxa(s, "pRedAliq")?,
                exige_taxa(s, "pAliqEfet")?,
            ))
        })
        .transpose()?;
    Ok((diferimento, devolucao, reducao))
}

fn ler_trib_regular(l: &mut Leitura<'_>, n: u32) -> Result<Option<GTribRegularData>, IniError> {
    let Some(s) = grupo(l, n, "gTribRegular")? else {
        return Ok(None);
    };
    Ok(Some(GTribRegularData::new(
        s.exige_texto("CSTReg")?,
        s.exige_texto("cClassTribReg")?,
        exige_taxa(s, "pAliqEfetRegIBSUF")?,
        exige_valor(s, "vTribRegIBSUF")?,
        exige_taxa(s, "pAliqEfetRegIBSMun")?,
        exige_valor(s, "vTribRegIBSMun")?,
        exige_taxa(s, "pAliqEfetRegCBS")?,
        exige_valor(s, "vTribRegCBS")?,
    )))
}

fn ler_trib_compra_gov(
    l: &mut Leitura<'_>,
    n: u32,
) -> Result<Option<GTribCompraGovData>, IniError> {
    let Some(s) = grupo(l, n, "gTribCompraGov")? else {
        return Ok(None);
    };
    Ok(Some(GTribCompraGovData::new(
        exige_taxa(s, "pAliqIBSUF")?,
        exige_valor(s, "vTribIBSUF")?,
        exige_taxa(s, "pAliqIBSMun")?,
        exige_valor(s, "vTribIBSMun")?,
        exige_taxa(s, "pAliqCBS")?,
        exige_valor(s, "vTribCBS")?,
    )))
}

/// Só os totais do item. O montador oficial grava os detalhes (`gMonoPadrao` e os demais) na
/// forma antiga do leiaute, que o XSD atual rejeita.
fn ler_mono(l: &mut Leitura<'_>, n: u32) -> Result<Option<GIbsCbsMonoData>, IniError> {
    let Some(s) = grupo(l, n, "gIBSCBSMono")? else {
        return Ok(None);
    };
    let totais = ["vTotIBSMonoItem", "vTotCBSMonoItem"];
    let detalhe = s.chaves().iter().find(|c| {
        !c.valor().is_empty() && !totais.iter().any(|t| t.eq_ignore_ascii_case(c.nome()))
    });
    if let Some(chave) = detalhe {
        let motivo = "o montador oficial ainda não gera o detalhe do monofásico no leiaute \
                      atual; informe só vTotIBSMonoItem e vTotCBSMonoItem";
        return Err(s.erro_na(chave, motivo));
    }
    Ok(Some(GIbsCbsMonoData::new(
        exige_valor(s, "vTotIBSMonoItem")?,
        exige_valor(s, "vTotCBSMonoItem")?,
    )))
}

/// `[gIBSCredPres001]` e `[gCBSCredPres001]`, com o cabeçalho comum em
/// `[gCredPresOper001]`.
fn ler_credito_presumido(
    l: &mut Leitura<'_>,
    n: u32,
) -> Result<Option<GCredPresOperData>, IniError> {
    let comum = grupo(l, n, "gCredPresOper")?;
    let ibs = grupo(l, n, "gIBSCredPres")?;
    let cbs = grupo(l, n, "gCBSCredPres")?;
    if comum.is_none() && ibs.is_none() && cbs.is_none() {
        return Ok(None);
    }
    let Some(s) = comum else {
        return Err(IniError::da_secao(
            format!("gCredPresOper{n:03}"),
            0,
            "seção obrigatória ausente: vBCCredPres e cCredPres do crédito presumido",
        ));
    };
    let mut g = GCredPresOperData::new(exige_valor(s, "vBCCredPres")?, s.exige_texto("cCredPres")?);
    g.x_dec_pag = s.texto("xDecPag");
    g.g_ibs_cred_pres = ibs.map(ler_credito).transpose()?;
    g.g_cbs_cred_pres = cbs.map(ler_credito).transpose()?;
    Ok(Some(g))
}

fn ler_credito(s: &Secao) -> Result<GIbsCredPresData, IniError> {
    let taxa = exige_taxa(s, "pCredPres")?;
    match (valor(s, "vCredPres")?, valor(s, "vCredPresCondSus")?) {
        (Some(v), None) => Ok(GIbsCredPresData::with_cred_pres(taxa, v)),
        (None, Some(v)) => Ok(GIbsCredPresData::with_cred_pres_cond_sus(taxa, v)),
        _ => Err(s.erro("informe um só entre vCredPres e vCredPresCondSus")),
    }
}

pub(super) fn ler_totais(
    l: &mut Leitura<'_>,
    dados: &mut InvoiceBuildData,
) -> Result<(), IniError> {
    if let Some(s) = l.doc.secao("ISTot").filter(|s| !s.vazia()) {
        l.conferencia.incluir(s, &[Tag("total"), Tag("ISTot")]);
        dados.is_tot = Some(IsTotData::new(exige_valor(s, "vIS")?));
    }
    let Some(s) = l.doc.secao("IBSCBSTot").filter(|s| !s.vazia()) else {
        return Ok(());
    };
    l.conferencia.incluir(s, &[Tag("total"), Tag("IBSCBSTot")]);
    let mut t = IbsCbsTotData::new(exige_valor(s, "vBCIBSCBS")?);
    if let Some(s) = grupo_do_total(l, "gIBS", "gIBS") {
        t.g_ibs_v_ibs = valor(s, "vIBS")?;
        t.g_ibs_v_cred_pres = valor(s, "vCredPres")?;
        t.g_ibs_v_cred_pres_cond_sus = valor(s, "vCredPresCondSus")?;
    }
    if let Some(s) = grupo_do_total(l, "gIBSUFTot", "gIBSUF") {
        t.g_ibs_uf_v_dif = valor(s, "vDif")?;
        t.g_ibs_uf_v_dev_trib = valor(s, "vDevTrib")?;
        t.g_ibs_uf_v_ibs_uf = valor(s, "vIBSUF")?;
    }
    if let Some(s) = grupo_do_total(l, "gIBSMunTot", "gIBSMun") {
        t.g_ibs_mun_v_dif = valor(s, "vDif")?;
        t.g_ibs_mun_v_dev_trib = valor(s, "vDevTrib")?;
        t.g_ibs_mun_v_ibs_mun = valor(s, "vIBSMun")?;
    }
    if let Some(s) = grupo_do_total(l, "gCBSTot", "gCBS") {
        t.g_cbs_v_dif = valor(s, "vDif")?;
        t.g_cbs_v_dev_trib = valor(s, "vDevTrib")?;
        t.g_cbs_v_cbs = valor(s, "vCBS")?;
        t.g_cbs_v_cred_pres = valor(s, "vCredPres")?;
        t.g_cbs_v_cred_pres_cond_sus = valor(s, "vCredPresCondSus")?;
    }
    if let Some(s) = grupo_do_total(l, "gMono", "gMono") {
        t.g_mono_v_ibs_mono = valor(s, "vIBSMono")?;
        t.g_mono_v_cbs_mono = valor(s, "vCBSMono")?;
        t.g_mono_v_ibs_mono_reten = valor(s, "vIBSMonoReten")?;
        t.g_mono_v_cbs_mono_reten = valor(s, "vCBSMonoReten")?;
        t.g_mono_v_ibs_mono_ret = valor(s, "vIBSMonoRet")?;
        t.g_mono_v_cbs_mono_ret = valor(s, "vCBSMonoRet")?;
    }
    if let Some(s) = grupo_do_total(l, "gEstornoCredTot", "gEstornoCred") {
        t.g_estorno_cred_v_ibs_est_cred = valor(s, "vIBSEstCred")?;
        t.g_estorno_cred_v_cbs_est_cred = valor(s, "vCBSEstCred")?;
    }
    if let Some(s) = grupo_do_total(l, "gTribSNTot", "gTribSN") {
        t.g_trib_sn_v_ibs_sn = valor(s, "vIBSSN")?;
        t.g_trib_sn_v_cbs_sn = valor(s, "vCBSSN")?;
    }
    dados.ibs_cbs_tot = Some(t);
    Ok(())
}

fn grupo_do_total<'d>(l: &mut Leitura<'d>, nome: &str, tag: &'static str) -> Option<&'d Secao> {
    let s = l.doc.secao(nome).filter(|s| !s.vazia())?;
    l.conferencia
        .incluir(s, &[Tag("total"), Tag("IBSCBSTot"), Tag(tag)]);
    Some(s)
}
