//! Deserialização dos 4 endpoints JSON oficiais da API SVRS Conformidade Fácil (CFF).
//!
//! Todos os percentuais decimais (`PercRedIbs`, `PercRedCbs`, `PAliqCredPresIbs`,
//! `PAliqCredPresCbs`) são lidos diretamente do texto JSON bruto via
//! [`serde_json::value::RawValue`] e convertidos usando aritmética inteira exata
//! — sem ponto flutuante.

use fiscal_core::newtypes::Rate4;
use serde::Deserialize;
use serde_json::value::RawValue;

use super::anexos::{ANEXOS_EMBARCADOS, Anexo, TipoCodigoAnexo, somente_digitos};
use super::catalogo::{CClassTribEntrada, CCredPresEntrada, CatalogoTributario, CstEntrada};
use super::ind_oper::{INDICADORES_EMBARCADOS, IndicadorOperacao};
use super::{CCREDPRES, Documento, Grupo, TipoAliquota};
use crate::erro::{Erro, Result};

/// Carrega o [`CatalogoTributario`] a partir dos JSONs oficiais SVRS CFF.
pub(crate) fn carregar_catalogo(
    class_trib_json: &str,
    cred_pres_json: Option<&str>,
    anexos_json: Option<&str>,
    ind_oper_json: Option<&str>,
) -> Result<CatalogoTributario> {
    let (csts, classificacoes) = parse_class_trib(class_trib_json)?;
    let creditos_presumidos = match cred_pres_json {
        Some(json) => parse_cred_pres(json)?,
        None => CCREDPRES.iter().map(CCredPresEntrada::from).collect(),
    };
    let anexos = match anexos_json {
        Some(json) => parse_anexos(json)?,
        None => ANEXOS_EMBARCADOS.iter().map(Anexo::from).collect(),
    };
    let indicadores_operacao = match ind_oper_json {
        Some(json) => parse_ind_oper(json)?,
        None => INDICADORES_EMBARCADOS
            .iter()
            .map(IndicadorOperacao::from)
            .collect(),
    };

    Ok(CatalogoTributario::novo(
        csts,
        classificacoes,
        creditos_presumidos,
        anexos,
        indicadores_operacao,
    ))
}

/// Faz o parsing exato de um valor JSON bruto (número ou string) para `Rate4`,
/// sem utilizar ponto flutuante.
///
/// Aceita valores como `60`, `60.0`, `12.3456`, `"60,5"`, `"7%"`.
/// Em caso de mais de 4 casas decimais, aplica arredondamento metade-para-cima.
pub(crate) fn parse_rate4_exato(bruto: &str) -> Result<Rate4> {
    let limpo = bruto.trim().trim_matches('"').trim();
    let sem_pct = limpo.strip_suffix('%').unwrap_or(limpo).trim();
    if sem_pct.is_empty() || sem_pct.starts_with('-') {
        return Err(Erro::JsonCffInvalido(format!(
            "percentual inválido no JSON CFF: {bruto}"
        )));
    }
    let sem_sinal = sem_pct.strip_prefix('+').unwrap_or(sem_pct);

    let (inteiro_str, fracao_str) = if let Some(pos) = sem_sinal.find(['.', ',']) {
        let (a, b) = sem_sinal.split_at(pos);
        let resto = &b[1..];
        if resto.contains(['.', ',']) {
            return Err(Erro::JsonCffInvalido(format!(
                "percentual com múltiplos separadores no JSON CFF: {bruto}"
            )));
        }
        (a, resto)
    } else {
        (sem_sinal, "")
    };

    if (inteiro_str.is_empty() && fracao_str.is_empty())
        || !inteiro_str.bytes().all(|b| b.is_ascii_digit())
        || !fracao_str.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(Erro::JsonCffInvalido(format!(
            "percentual malformado no JSON CFF: {bruto}"
        )));
    }

    let inteiro: i128 = if inteiro_str.is_empty() {
        0
    } else {
        inteiro_str.parse::<i128>().map_err(|_| {
            Erro::JsonCffInvalido(format!("parte inteira inválida no JSON CFF: {bruto}"))
        })?
    };

    // Constrói exatamente 4 casas decimais com arredondamento metade-para-cima na 5ª casa.
    let mut fracao_4: i128 = 0;
    let bytes = fracao_str.as_bytes();
    for i in 0..4 {
        let digito = bytes.get(i).map_or(0, |b| i128::from(b - b'0'));
        fracao_4 = fracao_4 * 10 + digito;
    }
    if bytes.get(4).is_some_and(|b| *b >= b'5') {
        fracao_4 += 1;
    }

    let total = inteiro
        .checked_mul(10_000)
        .and_then(|v| v.checked_add(fracao_4))
        .ok_or_else(|| Erro::JsonCffInvalido(format!("estouro em percentual CFF: {bruto}")))?;

    if !(0..=1_000_000).contains(&total) {
        return Err(Erro::JsonCffInvalido(format!(
            "percentual fora do intervalo 0..=100%: {bruto}"
        )));
    }

    Ok(Rate4(total as i64))
}

fn parse_data_opcional(texto: Option<&str>) -> Result<Option<(i16, i8, i8)>> {
    let Some(t) = texto.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let parte_data = t.split(['T', ' ']).next().unwrap_or(t);
    let mut partes = parte_data.split('-');
    let (Some(a), Some(m), Some(d), None) =
        (partes.next(), partes.next(), partes.next(), partes.next())
    else {
        return Err(Erro::JsonCffInvalido(format!(
            "data inválida no JSON CFF: {t:?}"
        )));
    };
    let ano: i16 = a
        .parse()
        .map_err(|_| Erro::JsonCffInvalido(format!("ano inválido no JSON CFF: {t:?}")))?;
    let mes: i8 = m
        .parse()
        .map_err(|_| Erro::JsonCffInvalido(format!("mês inválido no JSON CFF: {t:?}")))?;
    let dia: i8 = d
        .parse()
        .map_err(|_| Erro::JsonCffInvalido(format!("dia inválido no JSON CFF: {t:?}")))?;
    fiscal_core::FiscalDate::new(ano, mes, dia).map_err(|_| {
        Erro::JsonCffInvalido(format!("data fora do calendário no JSON CFF: {t:?}"))
    })?;
    Ok(Some((ano, mes, dia)))
}

fn parse_bool_raw(raw: Option<&RawValue>) -> bool {
    let Some(r) = raw else {
        return false;
    };
    let s = r.get().trim().trim_matches('"');
    matches!(
        s.to_ascii_lowercase().as_str(),
        "1" | "true" | "s" | "sim" | "yes"
    )
}

fn parse_u8_raw(raw: Option<&RawValue>) -> Result<u8> {
    let Some(r) = raw else {
        return Ok(0);
    };
    let s = r.get().trim().trim_matches('"');
    if s.is_empty() || s.eq_ignore_ascii_case("null") {
        return Ok(0);
    }
    s.parse::<u8>()
        .map_err(|_| Erro::JsonCffInvalido(format!("valor inteiro inválido no JSON CFF: {s:?}")))
}

fn parse_u32_opt_raw(raw: Option<&RawValue>) -> Result<Option<u32>> {
    let Some(r) = raw else {
        return Ok(None);
    };
    let s = r.get().trim().trim_matches('"');
    if s.is_empty() || s.eq_ignore_ascii_case("null") {
        return Ok(None);
    }
    s.parse::<u32>()
        .map(Some)
        .map_err(|_| Erro::JsonCffInvalido(format!("número de anexo inválido no JSON CFF: {s:?}")))
}

fn parse_string_opt_raw(raw: Option<&RawValue>) -> Option<String> {
    let r = raw?;
    let trimmed = r.get().trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("null") {
        return None;
    }
    if trimmed.starts_with('"') {
        serde_json::from_str::<String>(trimmed)
            .ok()
            .filter(|s| !s.trim().is_empty())
    } else {
        Some(trimmed.to_owned())
    }
}

fn parse_tipo_aliquota(raw: Option<&RawValue>) -> Result<TipoAliquota> {
    let Some(r) = raw else {
        return Ok(TipoAliquota::Padrao);
    };
    let s = r.get().trim().trim_matches('"');
    match s {
        "1" | "Padrão" | "Padrao" | "padrão" | "padrao" => Ok(TipoAliquota::Padrao),
        "2" | "Uniforme setorial" | "UniformeSetorial" => Ok(TipoAliquota::UniformeSetorial),
        "3" | "Uniforme nacional (referência)" | "Uniforme nacional" | "UniformeNacional" => {
            Ok(TipoAliquota::UniformeNacional)
        }
        "4" | "Fixa" | "fixa" => Ok(TipoAliquota::Fixa),
        "5" | "0" | "Sem alíquota" | "Sem aliquota" | "SemAliquota" | "" | "null" => {
            Ok(TipoAliquota::SemAliquota)
        }
        outro => Err(Erro::JsonCffInvalido(format!(
            "TipoAliq desconhecido no JSON CFF: {outro:?}"
        ))),
    }
}

macro_rules! coletar_documentos {
    ($item:expr) => {{
        let pares: [(&Option<Box<RawValue>>, Documento); 17] = [
            (&$item.ind_nfabi, Documento::NfeAbi),
            (&$item.ind_nfe, Documento::Nfe),
            (&$item.ind_nfce, Documento::Nfce),
            (&$item.ind_cte, Documento::Cte),
            (&$item.ind_cteos, Documento::CteOs),
            (&$item.ind_bpe, Documento::Bpe),
            (&$item.ind_bpeta, Documento::BpeTa),
            (&$item.ind_bpetm, Documento::BpeTm),
            (&$item.ind_nf3e, Documento::Nf3e),
            (&$item.ind_nfse, Documento::Nfse),
            (&$item.ind_nfsvia, Documento::NfseVia),
            (&$item.ind_nfcom, Documento::NfCom),
            (&$item.ind_nfag, Documento::NfAg),
            (&$item.ind_nfgas, Documento::NfGas),
            (&$item.ind_dere, Documento::Dere),
            (&$item.ind_dir, Documento::Dir),
            (&$item.ind_duimp, Documento::Duimp),
        ];
        pares
            .into_iter()
            .filter(|(raw, _)| parse_bool_raw(raw.as_deref()))
            .map(|(_, doc)| doc)
            .collect::<Vec<_>>()
    }};
}

// ── 1) classTrib ─────────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct CstJson {
    #[serde(alias = "Cst", alias = "cst")]
    cst: String,
    #[serde(default, alias = "NomeCst", alias = "nomeCst", alias = "DescricaoCst")]
    nome_cst: String,
    #[serde(default, alias = "IndExigeTrib", alias = "indExigeTrib")]
    ind_exige_trib: Option<Box<RawValue>>,
    #[serde(default, alias = "IndMonofasica", alias = "indMonofasica")]
    ind_monofasica: Option<Box<RawValue>>,
    #[serde(default, alias = "IndReducaoAliq", alias = "indReducaoAliq")]
    ind_reducao_aliq: Option<Box<RawValue>>,
    #[serde(default, alias = "IndDiferimento", alias = "indDiferimento")]
    ind_diferimento: Option<Box<RawValue>>,
    #[serde(default, alias = "IndReducaoBc", alias = "indReducaoBc")]
    ind_reducao_bc: Option<Box<RawValue>>,
    #[serde(
        default,
        alias = "IndTransferenciaCred",
        alias = "indTransferenciaCred"
    )]
    ind_transferencia_cred: Option<Box<RawValue>>,
    #[serde(default, alias = "IndCredPresIbsZfm", alias = "indCredPresIbsZfm")]
    ind_cred_pres_ibs_zfm: Option<Box<RawValue>>,
    #[serde(default, alias = "IndAjusteCompet", alias = "indAjusteCompet")]
    ind_ajuste_compet: Option<Box<RawValue>>,
    #[serde(default, alias = "DthPublicacao", alias = "dthPublicacao")]
    dth_publicacao: Option<String>,
    #[serde(default, alias = "DthIniVig", alias = "dthIniVig")]
    dth_ini_vig: Option<String>,
    #[serde(default, alias = "DthFimVig", alias = "dthFimVig")]
    dth_fim_vig: Option<String>,
    #[serde(
        default,
        alias = "ClassificacoesTributarias",
        alias = "classificacoesTributarias"
    )]
    classificacoes_tributarias: Vec<ClassTribItemJson>,
}

#[derive(Deserialize)]
struct ClassTribItemJson {
    #[serde(alias = "CodClassTrib", alias = "codClassTrib", alias = "cClassTrib")]
    cod_class_trib: String,
    #[serde(default, alias = "Cst", alias = "cst")]
    cst: Option<String>,
    #[serde(default, alias = "NomeClassTrib", alias = "nomeClassTrib")]
    nome_class_trib: String,
    #[serde(default, alias = "NomeReduzido", alias = "nomeReduzido")]
    nome_reduzido: Option<String>,
    #[serde(
        default,
        alias = "DispositivoLegal",
        alias = "dispositivoLegal",
        alias = "Lc214"
    )]
    dispositivo: Option<String>,
    #[serde(default, alias = "TexUrlLegislacao", alias = "texUrlLegislacao")]
    tex_url_legislacao: Option<String>,
    #[serde(default, alias = "NroAnexo", alias = "nroAnexo")]
    nro_anexo: Option<Box<RawValue>>,
    #[serde(default, alias = "TipoAliq", alias = "tipoAliq")]
    tipo_aliq: Option<Box<RawValue>>,
    #[serde(default, alias = "PercRedIbs", alias = "percRedIbs")]
    perc_red_ibs: Option<Box<RawValue>>,
    #[serde(default, alias = "PercRedCbs", alias = "percRedCbs")]
    perc_red_cbs: Option<Box<RawValue>>,
    #[serde(default, alias = "IndTribRegular", alias = "indTribRegular")]
    ind_trib_regular: Option<Box<RawValue>>,
    #[serde(default, alias = "IndPermiteCredPres", alias = "indPermiteCredPres")]
    ind_permite_cred_pres: Option<Box<RawValue>>,
    #[serde(
        default,
        alias = "IndMonoVal",
        alias = "indMonoVal",
        alias = "IndMonoPadrao"
    )]
    ind_mono_val: Option<Box<RawValue>>,
    #[serde(default, alias = "IndMonoRetem", alias = "indMonoRetem")]
    ind_mono_retem: Option<Box<RawValue>>,
    #[serde(default, alias = "IndMonoRet", alias = "indMonoRet")]
    ind_mono_ret: Option<Box<RawValue>>,
    #[serde(default, alias = "IndMonoDif", alias = "indMonoDif")]
    ind_mono_dif: Option<Box<RawValue>>,
    #[serde(default, alias = "IndPbioDiferenca", alias = "indPbioDiferenca")]
    ind_pbio_diferenca: Option<Box<RawValue>>,
    #[serde(default, alias = "IndEstornoCred", alias = "indEstornoCred")]
    ind_estorno_cred: Option<Box<RawValue>>,
    #[serde(default, alias = "TipoRbSn", alias = "tipoRbSn")]
    tipo_rb_sn: Option<Box<RawValue>>,
    #[serde(default, alias = "TipoDoacao", alias = "tipoDoacao")]
    tipo_doacao: Option<Box<RawValue>>,
    #[serde(default, alias = "DthPublicacao", alias = "dthPublicacao")]
    dth_publicacao: Option<String>,
    #[serde(default, alias = "DthIniVig", alias = "dthIniVig")]
    dth_ini_vig: Option<String>,
    #[serde(default, alias = "DthFimVig", alias = "dthFimVig")]
    dth_fim_vig: Option<String>,
    #[serde(default, alias = "IndNfe", alias = "indNfe", alias = "indNFe")]
    ind_nfe: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNfce", alias = "indNfce", alias = "indNFCe")]
    ind_nfce: Option<Box<RawValue>>,
    #[serde(default, alias = "IndCte", alias = "indCte", alias = "indCTe")]
    ind_cte: Option<Box<RawValue>>,
    #[serde(default, alias = "IndCteos", alias = "indCteos", alias = "indCTeOS")]
    ind_cteos: Option<Box<RawValue>>,
    #[serde(default, alias = "IndBpe", alias = "indBpe", alias = "indBPe")]
    ind_bpe: Option<Box<RawValue>>,
    #[serde(default, alias = "IndBpeta", alias = "indBpeta", alias = "indBPeTA")]
    ind_bpeta: Option<Box<RawValue>>,
    #[serde(default, alias = "IndBpetm", alias = "indBpetm", alias = "indBPeTM")]
    ind_bpetm: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNf3e", alias = "indNf3e", alias = "indNF3e")]
    ind_nf3e: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNfcom", alias = "indNfcom", alias = "indNFCom")]
    ind_nfcom: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNfse", alias = "indNfse", alias = "indNFSe")]
    ind_nfse: Option<Box<RawValue>>,
    #[serde(
        default,
        alias = "IndNfsvia",
        alias = "indNfsvia",
        alias = "IndNfseVia",
        alias = "indNFSeVia"
    )]
    ind_nfsvia: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNfag", alias = "indNfag", alias = "indNFAg")]
    ind_nfag: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNfgas", alias = "indNfgas", alias = "indNFGas")]
    ind_nfgas: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNfabi", alias = "indNfabi", alias = "indNFeABI")]
    ind_nfabi: Option<Box<RawValue>>,
    #[serde(default, alias = "IndDere", alias = "indDere", alias = "indDERE")]
    ind_dere: Option<Box<RawValue>>,
    #[serde(default, alias = "IndDir", alias = "indDir", alias = "indDIR")]
    ind_dir: Option<Box<RawValue>>,
    #[serde(default, alias = "IndDuimp", alias = "indDuimp", alias = "indDUIMP")]
    ind_duimp: Option<Box<RawValue>>,
}

fn parse_class_trib(json: &str) -> Result<(Vec<CstEntrada>, Vec<CClassTribEntrada>)> {
    let registros: Vec<CstJson> = serde_json::from_str(json)
        .map_err(|e| Erro::JsonCffInvalido(format!("erro ao ler JSON classTrib: {e}")))?;

    let mut csts = Vec::with_capacity(registros.len());
    let mut classes = Vec::new();

    for reg in registros {
        let mut grupos_cst = Vec::new();
        for (raw, grupo) in [
            (&reg.ind_exige_trib, Grupo::IbsCbs),
            (&reg.ind_monofasica, Grupo::IbsCbsMono),
            (&reg.ind_reducao_aliq, Grupo::Reducao),
            (&reg.ind_diferimento, Grupo::Diferimento),
            (&reg.ind_reducao_bc, Grupo::ReducaoBase),
            (&reg.ind_transferencia_cred, Grupo::TransferenciaCredito),
            (&reg.ind_cred_pres_ibs_zfm, Grupo::CreditoPresumidoIbsZfm),
            (&reg.ind_ajuste_compet, Grupo::AjusteCompetencia),
        ] {
            if parse_bool_raw(raw.as_deref()) {
                grupos_cst.push(grupo);
            }
        }

        let cst_inicio = parse_data_opcional(reg.dth_ini_vig.as_deref())?;
        let cst_fim = parse_data_opcional(reg.dth_fim_vig.as_deref())?;
        let cst_pub = parse_data_opcional(reg.dth_publicacao.as_deref())?;

        csts.push(CstEntrada {
            codigo: reg.cst.clone(),
            descricao: reg.nome_cst,
            grupos: grupos_cst,
            publicacao: cst_pub,
            inicio: cst_inicio,
            fim: cst_fim,
        });

        for item in reg.classificacoes_tributarias {
            let mut grupos_classe = Vec::new();
            for (raw, grupo) in [
                (&item.ind_trib_regular, Grupo::TributacaoRegular),
                (&item.ind_permite_cred_pres, Grupo::CreditoPresumidoOperacao),
                (&item.ind_mono_val, Grupo::MonofasiaPadrao),
                (&item.ind_mono_retem, Grupo::MonofasiaRetencao),
                (&item.ind_mono_ret, Grupo::MonofasiaRetidaAnteriormente),
                (&item.ind_mono_dif, Grupo::MonofasiaDiferimento),
                (&item.ind_pbio_diferenca, Grupo::DiferencaBiocombustivel),
                (&item.ind_estorno_cred, Grupo::EstornoCredito),
            ] {
                if parse_bool_raw(raw.as_deref()) {
                    grupos_classe.push(grupo);
                }
            }

            let reducao_ibs = match item.perc_red_ibs.as_deref() {
                Some(r) if !r.get().trim().eq_ignore_ascii_case("null") => {
                    parse_rate4_exato(r.get())?
                }
                _ => Rate4(0),
            };
            let reducao_cbs = match item.perc_red_cbs.as_deref() {
                Some(r) if !r.get().trim().eq_ignore_ascii_case("null") => {
                    parse_rate4_exato(r.get())?
                }
                _ => Rate4(0),
            };

            let inicio = parse_data_opcional(item.dth_ini_vig.as_deref())?
                .or(cst_inicio)
                .unwrap_or((2026, 1, 1));
            let fim = parse_data_opcional(item.dth_fim_vig.as_deref())?;
            let publicacao = parse_data_opcional(item.dth_publicacao.as_deref())?;
            let documentos = coletar_documentos!(item);

            let cst_item = item
                .cst
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| reg.cst.clone());

            classes.push(CClassTribEntrada {
                codigo: item.cod_class_trib,
                cst: cst_item,
                nome: item.nome_class_trib,
                nome_reduzido: item.nome_reduzido.filter(|s| !s.trim().is_empty()),
                dispositivo: item.dispositivo.filter(|s| !s.trim().is_empty()),
                nro_anexo: parse_u32_opt_raw(item.nro_anexo.as_deref())?,
                url_legislacao: item.tex_url_legislacao.filter(|s| !s.trim().is_empty()),
                tipo_aliquota: parse_tipo_aliquota(item.tipo_aliq.as_deref())?,
                reducao_ibs,
                reducao_cbs,
                grupos: grupos_classe,
                tp_rbsn: parse_u8_raw(item.tipo_rb_sn.as_deref())?,
                tp_doacao: parse_u8_raw(item.tipo_doacao.as_deref())?,
                publicacao,
                inicio,
                fim,
                documentos,
            });
        }
    }

    Ok((csts, classes))
}

// ── 2) credPresumido ─────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct CredPresJson {
    #[serde(
        alias = "Codigo",
        alias = "codigo",
        alias = "CodCredPres",
        alias = "cCredPres"
    )]
    codigo: String,
    #[serde(default, alias = "Descricao", alias = "descricao")]
    descricao: String,
    #[serde(
        default,
        alias = "DispositivoLegal",
        alias = "dispositivoLegal",
        alias = "Lc214"
    )]
    dispositivo: Option<String>,
    #[serde(
        default,
        alias = "ApropriaDfe",
        alias = "apropriaDfe",
        alias = "ViaNota"
    )]
    apropria_dfe: Option<Box<RawValue>>,
    #[serde(
        default,
        alias = "ApropriaEvento",
        alias = "apropriaEvento",
        alias = "ViaEvento"
    )]
    apropria_evento: Option<Box<RawValue>>,
    #[serde(
        default,
        alias = "DeduzCredPres",
        alias = "deduzCredPres",
        alias = "DeduzValorTotal",
        alias = "IndDeduzCredPres"
    )]
    deduz_cred_pres: Option<Box<RawValue>>,
    #[serde(
        default,
        alias = "DeclaraPagamento",
        alias = "declaraPagamento",
        alias = "IndDecPag"
    )]
    declara_pagamento: Option<Box<RawValue>>,
    #[serde(
        default,
        alias = "AplicavelCbs",
        alias = "aplicavelCbs",
        alias = "IndGCbsCredPres",
        alias = "GrupoCbs"
    )]
    aplicavel_cbs: Option<Box<RawValue>>,
    #[serde(
        default,
        alias = "AplicavelIbs",
        alias = "aplicavelIbs",
        alias = "IndGIbsCredPres",
        alias = "GrupoIbs"
    )]
    aplicavel_ibs: Option<Box<RawValue>>,
    #[serde(
        default,
        alias = "PAliqCredPresCbs",
        alias = "pAliqCredPresCbs",
        alias = "pAliqCredPresCBS",
        alias = "PercentualCbs"
    )]
    percentual_cbs: Option<Box<RawValue>>,
    #[serde(
        default,
        alias = "PAliqCredPresIbs",
        alias = "pAliqCredPresIbs",
        alias = "pAliqCredPresIBS",
        alias = "PercentualIbs"
    )]
    percentual_ibs: Option<Box<RawValue>>,
    #[serde(
        default,
        alias = "PRedTransicaoIbs",
        alias = "pRedTransicaoIbs",
        alias = "pRedTransicaoIBS",
        alias = "ReducaoTransicaoIbs"
    )]
    reducao_transicao_ibs: Option<Box<RawValue>>,
    #[serde(
        default,
        alias = "NotaReferenciada",
        alias = "notaReferenciada",
        alias = "CClassTribNotaReferenciada"
    )]
    nota_referenciada: Option<String>,
    #[serde(
        default,
        alias = "DthIniVigCbs",
        alias = "dthIniVigCbs",
        alias = "DthIniVigCBS"
    )]
    dth_ini_vig_cbs: Option<String>,
    #[serde(
        default,
        alias = "DthFimVigCbs",
        alias = "dthFimVigCbs",
        alias = "DthFimVigCBS"
    )]
    dth_fim_vig_cbs: Option<String>,
    #[serde(
        default,
        alias = "DthIniVigIbs",
        alias = "dthIniVigIbs",
        alias = "DthIniVigIBS"
    )]
    dth_ini_vig_ibs: Option<String>,
    #[serde(
        default,
        alias = "DthFimVigIbs",
        alias = "dthFimVigIbs",
        alias = "DthFimVigIBS"
    )]
    dth_fim_vig_ibs: Option<String>,
    #[serde(default, alias = "IndNfe", alias = "indNfe", alias = "indNFe")]
    ind_nfe: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNfce", alias = "indNfce", alias = "indNFCe")]
    ind_nfce: Option<Box<RawValue>>,
    #[serde(default, alias = "IndCte", alias = "indCte", alias = "indCTe")]
    ind_cte: Option<Box<RawValue>>,
    #[serde(default, alias = "IndCteos", alias = "indCteos", alias = "indCTeOS")]
    ind_cteos: Option<Box<RawValue>>,
    #[serde(default, alias = "IndBpe", alias = "indBpe", alias = "indBPe")]
    ind_bpe: Option<Box<RawValue>>,
    #[serde(default, alias = "IndBpeta", alias = "indBpeta", alias = "indBPeTA")]
    ind_bpeta: Option<Box<RawValue>>,
    #[serde(default, alias = "IndBpetm", alias = "indBpetm", alias = "indBPeTM")]
    ind_bpetm: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNf3e", alias = "indNf3e", alias = "indNF3e")]
    ind_nf3e: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNfcom", alias = "indNfcom", alias = "indNFCom")]
    ind_nfcom: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNfse", alias = "indNfse", alias = "indNFSe")]
    ind_nfse: Option<Box<RawValue>>,
    #[serde(
        default,
        alias = "IndNfsvia",
        alias = "indNfsvia",
        alias = "IndNfseVia",
        alias = "indNFSeVia"
    )]
    ind_nfsvia: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNfag", alias = "indNfag", alias = "indNFAg")]
    ind_nfag: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNfgas", alias = "indNfgas", alias = "indNFGas")]
    ind_nfgas: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNfabi", alias = "indNfabi", alias = "indNFeABI")]
    ind_nfabi: Option<Box<RawValue>>,
    #[serde(default, alias = "IndDere", alias = "indDere", alias = "indDERE")]
    ind_dere: Option<Box<RawValue>>,
    #[serde(default, alias = "IndDir", alias = "indDir", alias = "indDIR")]
    ind_dir: Option<Box<RawValue>>,
    #[serde(default, alias = "IndDuimp", alias = "indDuimp", alias = "indDUIMP")]
    ind_duimp: Option<Box<RawValue>>,
}

fn parse_cred_pres(json: &str) -> Result<Vec<CCredPresEntrada>> {
    let registros: Vec<CredPresJson> = serde_json::from_str(json)
        .map_err(|e| Erro::JsonCffInvalido(format!("erro ao ler JSON credPresumido: {e}")))?;

    let mut saida = Vec::with_capacity(registros.len());
    for r in registros {
        let pct_cbs = parse_string_opt_raw(r.percentual_cbs.as_deref());
        let pct_ibs = parse_string_opt_raw(r.percentual_ibs.as_deref());
        let red_ibs = parse_string_opt_raw(r.reducao_transicao_ibs.as_deref());

        let inicio_cbs = parse_data_opcional(r.dth_ini_vig_cbs.as_deref())?;
        let fim_cbs = parse_data_opcional(r.dth_fim_vig_cbs.as_deref())?;
        let inicio_ibs = parse_data_opcional(r.dth_ini_vig_ibs.as_deref())?;
        let fim_ibs = parse_data_opcional(r.dth_fim_vig_ibs.as_deref())?;

        let grupo_cbs =
            parse_bool_raw(r.aplicavel_cbs.as_deref()) || inicio_cbs.is_some() || pct_cbs.is_some();
        let grupo_ibs =
            parse_bool_raw(r.aplicavel_ibs.as_deref()) || inicio_ibs.is_some() || pct_ibs.is_some();
        let documentos = coletar_documentos!(r);

        saida.push(CCredPresEntrada {
            codigo: r.codigo,
            descricao: r.descricao,
            dispositivo: r.dispositivo.unwrap_or_default(),
            via_nota: parse_bool_raw(r.apropria_dfe.as_deref()),
            via_evento: parse_bool_raw(r.apropria_evento.as_deref()),
            deduz_do_tributo: parse_bool_raw(r.deduz_cred_pres.as_deref()),
            grupo_cbs,
            grupo_ibs,
            exige_declaracao_pagamento: parse_bool_raw(r.declara_pagamento.as_deref()),
            percentual_cbs: pct_cbs,
            percentual_ibs: pct_ibs,
            reducao_transicao_ibs: red_ibs,
            nota_referenciada: r.nota_referenciada.unwrap_or_default(),
            inicio_cbs,
            fim_cbs,
            inicio_ibs,
            fim_ibs,
            documentos,
        });
    }

    Ok(saida)
}

// ── 3) anexos ────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct AnexoJson {
    #[serde(default, alias = "CodIntProdServ", alias = "codIntProdServ")]
    cod_int_prod_serv: Option<Box<RawValue>>,
    #[serde(alias = "NroAnexo", alias = "nroAnexo")]
    nro_anexo: Box<RawValue>,
    #[serde(default, alias = "DescAnexo", alias = "descAnexo")]
    desc_anexo: String,
    #[serde(default, alias = "NroItemAnexoLei", alias = "nroItemAnexoLei")]
    nro_item_anexo_lei: Option<Box<RawValue>>,
    #[serde(default, alias = "DescItemAnexo", alias = "descItemAnexo")]
    desc_item_anexo: String,
    #[serde(alias = "CodNcmNbs", alias = "codNcmNbs")]
    cod_ncm_nbs: String,
    #[serde(alias = "TipoCodigo", alias = "tipoCodigo")]
    tipo_codigo: String,
    #[serde(default, alias = "TipoPermissao", alias = "tipoPermissao")]
    tipo_permissao: Option<String>,
    #[serde(default, alias = "DescCondicao", alias = "descCondicao")]
    desc_condicao: Option<String>,
    #[serde(default, alias = "DescExcecao", alias = "descExcecao")]
    desc_excecao: Option<String>,
    #[serde(default, alias = "Observacao", alias = "observacao")]
    observacao: Option<String>,
    #[serde(default, alias = "DthIniVig", alias = "dthIniVig")]
    dth_ini_vig: Option<String>,
    #[serde(default, alias = "DthFimVig", alias = "dthFimVig")]
    dth_fim_vig: Option<String>,
}

fn parse_anexos(json: &str) -> Result<Vec<Anexo>> {
    let registros: Vec<AnexoJson> = serde_json::from_str(json)
        .map_err(|e| Erro::JsonCffInvalido(format!("erro ao ler JSON anexos: {e}")))?;

    let mut saida = Vec::with_capacity(registros.len());
    for r in registros {
        let nro_anexo = parse_u32_opt_raw(Some(&r.nro_anexo))?.ok_or_else(|| {
            Erro::JsonCffInvalido("campo NroAnexo ausente ou nulo no JSON anexos".into())
        })?;
        let tipo_codigo = match r.tipo_codigo.trim().to_ascii_uppercase().as_str() {
            "NCM" => TipoCodigoAnexo::Ncm,
            "NBS" => TipoCodigoAnexo::Nbs,
            outro => {
                return Err(Erro::JsonCffInvalido(format!(
                    "TipoCodigo inválido no JSON anexos: {outro:?}"
                )));
            }
        };
        let inicio = parse_data_opcional(r.dth_ini_vig.as_deref())?.unwrap_or((2026, 1, 1));
        let fim = parse_data_opcional(r.dth_fim_vig.as_deref())?;

        saida.push(Anexo {
            cod_int_prod_serv: parse_string_opt_raw(r.cod_int_prod_serv.as_deref()),
            nro_anexo,
            desc_anexo: r.desc_anexo,
            nro_item_anexo_lei: parse_string_opt_raw(r.nro_item_anexo_lei.as_deref())
                .unwrap_or_default(),
            desc_item_anexo: r.desc_item_anexo,
            cod_ncm_nbs: somente_digitos(&r.cod_ncm_nbs),
            tipo_codigo,
            tipo_permissao: r.tipo_permissao.filter(|s| !s.trim().is_empty()),
            desc_condicao: r.desc_condicao.filter(|s| !s.trim().is_empty()),
            desc_excecao: r.desc_excecao.filter(|s| !s.trim().is_empty()),
            observacao: r.observacao.filter(|s| !s.trim().is_empty()),
            inicio,
            fim,
        });
    }

    Ok(saida)
}

// ── 4) indOper ───────────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct IndOperJson {
    #[serde(alias = "Codigo", alias = "codigo", alias = "CodIndOp")]
    codigo: String,
    #[serde(default, alias = "Nome", alias = "nome")]
    nome: String,
    #[serde(default, alias = "DispositivoLegal", alias = "dispositivoLegal")]
    dispositivo_legal: String,
    #[serde(default, alias = "Local", alias = "local")]
    local: String,
    #[serde(default, alias = "LocalFornecedor", alias = "localFornecedor")]
    local_fornecedor: Option<String>,
    #[serde(
        default,
        alias = "CaracteristicaFornecedor",
        alias = "caracteristicaFornecedor"
    )]
    caracteristica_fornecedor: Option<String>,
    #[serde(default, alias = "DthPublicacao", alias = "dthPublicacao")]
    dth_publicacao: Option<String>,
    #[serde(default, alias = "DthIniVig", alias = "dthIniVig")]
    dth_ini_vig: Option<String>,
    #[serde(default, alias = "DthFimVig", alias = "dthFimVig")]
    dth_fim_vig: Option<String>,
    #[serde(default, alias = "IndNfe", alias = "indNfe", alias = "indNFe")]
    ind_nfe: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNfce", alias = "indNfce", alias = "indNFCe")]
    ind_nfce: Option<Box<RawValue>>,
    #[serde(default, alias = "IndCte", alias = "indCte", alias = "indCTe")]
    ind_cte: Option<Box<RawValue>>,
    #[serde(default, alias = "IndCteos", alias = "indCteos", alias = "indCTeOS")]
    ind_cteos: Option<Box<RawValue>>,
    #[serde(default, alias = "IndBpe", alias = "indBpe", alias = "indBPe")]
    ind_bpe: Option<Box<RawValue>>,
    #[serde(default, alias = "IndBpeta", alias = "indBpeta", alias = "indBPeTA")]
    ind_bpeta: Option<Box<RawValue>>,
    #[serde(default, alias = "IndBpetm", alias = "indBpetm", alias = "indBPeTM")]
    ind_bpetm: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNf3e", alias = "indNf3e", alias = "indNF3e")]
    ind_nf3e: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNfcom", alias = "indNfcom", alias = "indNFCom")]
    ind_nfcom: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNfse", alias = "indNfse", alias = "indNFSe")]
    ind_nfse: Option<Box<RawValue>>,
    #[serde(
        default,
        alias = "IndNfsvia",
        alias = "indNfsvia",
        alias = "IndNfseVia",
        alias = "indNFSeVia"
    )]
    ind_nfsvia: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNfag", alias = "indNfag", alias = "indNFAg")]
    ind_nfag: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNfgas", alias = "indNfgas", alias = "indNFGas")]
    ind_nfgas: Option<Box<RawValue>>,
    #[serde(default, alias = "IndNfabi", alias = "indNfabi", alias = "indNFeABI")]
    ind_nfabi: Option<Box<RawValue>>,
    #[serde(default, alias = "IndDere", alias = "indDere", alias = "indDERE")]
    ind_dere: Option<Box<RawValue>>,
    #[serde(default, alias = "IndDir", alias = "indDir", alias = "indDIR")]
    ind_dir: Option<Box<RawValue>>,
    #[serde(default, alias = "IndDuimp", alias = "indDuimp", alias = "indDUIMP")]
    ind_duimp: Option<Box<RawValue>>,
}

fn parse_ind_oper(json: &str) -> Result<Vec<IndicadorOperacao>> {
    let registros: Vec<IndOperJson> = serde_json::from_str(json)
        .map_err(|e| Erro::JsonCffInvalido(format!("erro ao ler JSON indOper: {e}")))?;

    let mut saida = Vec::with_capacity(registros.len());
    for r in registros {
        let publicacao = parse_data_opcional(r.dth_publicacao.as_deref())?;
        let inicio = parse_data_opcional(r.dth_ini_vig.as_deref())?.unwrap_or((2026, 1, 1));
        let fim = parse_data_opcional(r.dth_fim_vig.as_deref())?;
        let documentos = coletar_documentos!(r);

        saida.push(IndicadorOperacao {
            codigo: r.codigo,
            nome: r.nome,
            dispositivo_legal: r.dispositivo_legal,
            local: r.local,
            local_fornecedor: r.local_fornecedor.filter(|s| !s.trim().is_empty()),
            caracteristica_fornecedor: r.caracteristica_fornecedor.filter(|s| !s.trim().is_empty()),
            publicacao,
            inicio,
            fim,
            documentos,
        });
    }

    Ok(saida)
}
