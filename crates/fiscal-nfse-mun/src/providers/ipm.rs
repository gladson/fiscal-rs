//! Provedor **IPM** (Atende.Net / `WNERestServiceNFSe`) — XML proprietário `<nfse>`.
//!
//! Implementado conforme as Notas Técnicas oficiais da IPM Sistemas:
//! - Nota Técnica nº 35/2021 (versão 2.9, 25/11/2025) — Web Service para emissão,
//!   consulta e cancelamento de NFS-e via HTTP POST síncrono `multipart/form-data`
//!   (campo `xml`) com autenticação HTTP Basic (`usuario:senha`), decimais com
//!   vírgula, datas `DD/MM/AAAA` e código TOM/SIAFI do município.
//! - Nota Técnica nº 122/2025 (versão 1.7, 12/08/2026) — bloco opcional `<IBSCBS>`
//!   e tag `<nfse_teste>1</nfse_teste>` para homologação.
//!
//! Municípios mapeados no catálogo (confirmados via portais oficiais):
//! - Cascavel/PR (`4104808`, TOM `7493`)
//! - Rio do Sul/SC (`4214805`, TOM `8291`)
//! - Timbó/SC (`4218202`, TOM `8357`)
//!
//! Outros municípios que utilizam Atende.Net podem operar via
//! `ProviderCtx::endpoint_override` e `ProviderCtx::codigo_tom`.

#![cfg(feature = "client")]

use base64::Engine as _;
use fiscal_core::xml_utils::{TagContent, tag};
use fiscal_crypto::certificate::{SignatureAlgorithm, sign_abrasf_element_with_algorithm};
use quick_xml::Reader;
use quick_xml::events::Event;

use crate::abrasf::formatar_mensagens;
use crate::abrasf::parser::resolver_referencia_xml;
use crate::capabilities::{AutenticacaoSuportada, ProviderCapabilities};
use crate::catalog::{DestinoNfse, resolve_municipio};
use crate::error::{MunError, Result};
use crate::model::{Ambiente, CancelInput, EmitInput, EmitOutput, MensagemRetorno, Status};
use crate::provider::{MunicipalProvider, ProviderCtx};
use crate::providers::Endpoints;

/// **IPM** — Atende.Net (`WNERestServiceNFSe`), XML próprio `<nfse>`.
pub struct Ipm;

/// Instância estática do provedor IPM.
pub static IPM: Ipm = Ipm;

impl Ipm {
    /// Endpoints de referência (Cascavel/PR); nunca são usados como fallback
    /// silencioso para municípios não mapeados (use o catálogo ou
    /// `ProviderCtx::endpoint_override`).
    pub const ENDPOINTS: Endpoints = Endpoints {
        homologacao: "https://cascavel.atende.net/?pg=rest&service=WNERestServiceNFSe",
        producao: "https://cascavel.atende.net/?pg=rest&service=WNERestServiceNFSe",
    };

    /// Capacidades oficiais suportadas pelo Web Service IPM (NTE 35/2021).
    pub const fn caps() -> ProviderCapabilities {
        ProviderCapabilities {
            emitir_unitario: true,
            emitir_lote_sincrono: false,
            emitir_lote_assincrono: false,
            cancelar: true,
            substituir: false,
            consultar_por_numero: true,
            consultar_lote: false,
            consultar_situacao_lote: false,
            consultar_por_rps: false,
            consultar_por_faixa: false,
            consultar_por_periodo: false,
            gerar_link: false,
            consultar_link: false,
            autenticacao: AutenticacaoSuportada {
                mtls: true,
                usuario_senha: true,
                token: false,
            },
        }
    }
}

/// Retorna o código TOM/SIAFI (Receita Federal) para os municípios IPM mapeados.
pub fn codigo_tom_por_ibge(ibge: &str) -> Option<&'static str> {
    match ibge {
        "4104808" => Some("7493"), // Cascavel/PR
        "4214805" => Some("8291"), // Rio do Sul/SC
        "4218202" => Some("8357"), // Timbó/SC
        _ => None,
    }
}

/// Filtra apenas dígitos ASCII.
fn digits(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// Formata centavos inteiros (`i64`) com vírgula decimal (ex.: `150050` → `"1500,50"`),
/// sem ponto flutuante (conforme NTE 35/2021 §4).
pub fn centavos_virgula(v: i64) -> String {
    if v < 0 {
        let abs = v.unsigned_abs();
        format!("-{},{:02}", abs / 100, abs % 100)
    } else {
        format!("{},{:02}", v / 100, v % 100)
    }
}

/// Formata alíquota percentual (ex.: `"2.00"` ou `"2,5"`) com vírgula decimal e
/// duas casas sem ponto flutuante, retornando também os centésimos de ponto
/// percentual (`"2.00"` → `200`).
fn parse_aliquota_ipm(percentual: &str) -> Result<(String, i64)> {
    let texto = percentual.trim().replace(',', ".");
    let (inteiro, casas) = texto.split_once('.').unwrap_or((&texto, "0"));
    let ok_dig = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !ok_dig(inteiro) || !ok_dig(casas) {
        return Err(MunError::Validacao(format!(
            "alíquota do ISS inválida para IPM: {percentual:?}"
        )));
    }
    let significativas = casas.trim_end_matches('0');
    if significativas.len() > 2 {
        return Err(MunError::Validacao(format!(
            "alíquota do ISS com mais de duas casas decimais: {percentual:?}"
        )));
    }
    let centesimos: i64 = format!("{inteiro}{significativas:0<2}")
        .parse()
        .ok()
        .filter(|&c| (0..=10_000).contains(&c))
        .ok_or_else(|| {
            MunError::Validacao(format!(
                "alíquota do ISS fora da faixa 0..100: {percentual:?}"
            ))
        })?;
    Ok((
        format!("{},{:02}", centesimos / 100, centesimos % 100),
        centesimos,
    ))
}

/// Calcula o valor do ISS retido em centavos sem ponto flutuante (arredondamento
/// ABNT NBR 5891 / metade para o par, conforme NTE 35/2021 §4.13).
///
/// `base_centavos * aliquota_centesimos / 10_000`.
fn calcular_iss_centavos_abnt(base_centavos: i64, aliquota_centesimos: i64) -> i64 {
    if base_centavos <= 0 || aliquota_centesimos <= 0 {
        return 0;
    }
    let num = i128::from(base_centavos) * i128::from(aliquota_centesimos);
    let den: i128 = 10_000;
    let q = num / den;
    let r = num % den;
    let metade = den / 2;
    let arredondado = if r > metade || (r == metade && q % 2 != 0) {
        q + 1
    } else {
        q
    };
    i64::try_from(arredondado).unwrap_or(0)
}

/// Converte data ISO (`AAAA-MM-DD` ou `AAAA-MM-DDTHH:MM:SS...`) para `DD/MM/AAAA`
/// e opcionalmente extrai `HH:MM:SS` (NTE 35/2021 §4.1).
pub fn iso_para_data_ipm(iso: &str) -> Result<(String, Option<String>)> {
    let trimmed = iso.trim();
    let (data_part, hora_part) = match trimmed.split_once('T') {
        Some((d, h)) => {
            let limpa = h
                .split(['+', '-', 'Z'])
                .next()
                .filter(|v| v.len() >= 8)
                .map(|v| v[..8].to_owned());
            (d, limpa)
        }
        None => (trimmed, None),
    };
    let partes: Vec<&str> = data_part.split('-').collect();
    if partes.len() == 3
        && partes[0].len() == 4
        && partes[1].len() == 2
        && partes[2].len() == 2
        && partes.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()))
    {
        return Ok((
            format!("{}/{}/{}", partes[2], partes[1], partes[0]),
            hora_part,
        ));
    }
    // Aceita data já em DD/MM/AAAA.
    let barras: Vec<&str> = data_part.split('/').collect();
    if barras.len() == 3
        && barras[0].len() == 2
        && barras[1].len() == 2
        && barras[2].len() == 4
        && barras.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()))
    {
        return Ok((data_part.to_owned(), hora_part));
    }
    Err(MunError::Validacao(format!(
        "data inválida para IPM (esperado ISO AAAA-MM-DD ou DD/MM/AAAA): {iso:?}"
    )))
}

/// Valida o município no catálogo e resolve o endpoint IPM sem fallback para
/// outro município.
///
/// - Municípios mapeados no catálogo para outro provedor ou Padrão Nacional são
///   recusados mesmo com `endpoint_override`.
/// - Municípios não mapeados exigem `ProviderCtx::endpoint_override`.
/// - Sem `ibge` e sem `endpoint_override`, devolve erro de validação antes da rede.
fn validar_e_resolver_endpoint_ipm(ibge: Option<&str>, ctx: &ProviderCtx) -> Result<String> {
    let override_url = ctx
        .endpoint_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let cod = ibge.map(str::trim).filter(|s| !s.is_empty());

    if let Some(c) = cod {
        match resolve_municipio(c) {
            Some(DestinoNfse::Municipal(b)) if b.provedor == "IPM" => {
                if let Some(ov) = override_url {
                    return Ok(ov.to_owned());
                }
                return Ok(match ctx.ambiente {
                    Ambiente::Producao => b.endpoint_producao,
                    Ambiente::Homologacao => b.endpoint_homologacao,
                });
            }
            Some(_) => {
                return Err(MunError::MunicipioNaoSuportado(format!(
                    "município {c} está mapeado para outro provedor/destino, não para IPM"
                )));
            }
            None => {
                if let Some(ov) = override_url {
                    return Ok(ov.to_owned());
                }
                return Err(MunError::MunicipioNaoSuportado(format!(
                    "município {c} não está mapeado no catálogo para IPM; informe ProviderCtx::endpoint_override"
                )));
            }
        }
    }

    if let Some(ov) = override_url {
        return Ok(ov.to_owned());
    }
    Err(MunError::Validacao(
        "ctx.codigo_municipio ou ProviderCtx::endpoint_override é obrigatório para IPM".into(),
    ))
}

/// Determina o código TOM efetivo do prestador: prioriza `ctx.codigo_tom`, depois
/// o mapa oficial pelo IBGE.
fn resolver_tom_prestador(ctx: &ProviderCtx, ibge: Option<&str>) -> Result<String> {
    if let Some(tom) = ctx
        .codigo_tom
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let limpo = digits(tom);
        if limpo.is_empty() {
            return Err(MunError::Validacao(
                "codigo_tom deve conter apenas dígitos".into(),
            ));
        }
        return Ok(limpo);
    }
    let Some(c) = ibge.map(str::trim).filter(|s| !s.is_empty()) else {
        return Err(MunError::Validacao(
            "informe ctx.codigo_municipio ou ProviderCtx::codigo_tom para resolver o código TOM no IPM"
                .into(),
        ));
    };
    codigo_tom_por_ibge(c).map(str::to_owned).ok_or_else(|| {
        MunError::Validacao(format!(
            "código TOM não encontrado para o IBGE {c}; informe ProviderCtx::codigo_tom"
        ))
    })
}

/// Mapeia exigibilidade/retenção do modelo comum para a tabela oficial de Situação
/// Tributária IPM (NTE 35/2021 §4.9, Tabela 13).
fn situacao_tributaria_ipm(
    iss_retido: bool,
    exigibilidade_iss: Option<u8>,
    valor_deducoes: i64,
) -> &'static str {
    match exigibilidade_iss {
        Some(2) => "14", // Não incidência -> NTRIB
        Some(3) => "6",  // Isenção -> ISE
        Some(5) => "7",  // Imunidade -> IMU
        _ => match (iss_retido, valor_deducoes > 0) {
            (false, false) => "0", // TI - Tributada Integralmente
            (true, false) => "2",  // TIST - Substituição Tributária (tomador PJ)
            (false, true) => "3",  // TRBC - Redução da base de cálculo
            (true, true) => "5",   // TRBCST - Redução da base + ST
        },
    }
}

/// Monta o XML `<nfse>` de emissão no leiaute IPM (NTE 35/2021 v2.9 e NTE 122/2025 v1.7).
///
/// Quando `assinar_id_nota` é `true`, adiciona o atributo `id="nota"` em `<nfse>`
/// (NTE 35/2021 §4.10). Em `Ambiente::Homologacao`, inclui `<nfse_teste>1</nfse_teste>`
/// (NTE 35/2021 §4.8).
pub fn build_emissao_xml(
    input: &EmitInput,
    ambiente: Ambiente,
    codigo_tom_prestador: &str,
    codigo_tom_tomador: Option<&str>,
    assinar_id_nota: bool,
) -> Result<String> {
    let e = &input.emitente;
    let r = &input.rps;
    let s = &r.servico;

    let cnpj_prest = digits(&e.cnpj);
    if cnpj_prest.is_empty() {
        return Err(MunError::Validacao(
            "CNPJ/CPF do prestador é obrigatório para IPM".into(),
        ));
    }
    if s.valor_centavos <= 0 {
        return Err(MunError::Validacao(
            "valor do serviço deve ser maior que zero para IPM".into(),
        ));
    }
    let item_limpo = digits(&s.item_lista_servico);
    if item_limpo.is_empty() {
        return Err(MunError::Validacao(
            "item_lista_servico é obrigatório para IPM".into(),
        ));
    }
    if s.discriminacao.trim().is_empty() {
        return Err(MunError::Validacao(
            "discriminacao do serviço é obrigatória para IPM".into(),
        ));
    }

    let (data_fato, _hora) =
        iso_para_data_ipm(r.competencia.as_deref().unwrap_or(&r.data_emissao))?;
    let (aliq_fmt, aliq_cent) = match s.aliquota_iss.as_deref() {
        Some(a) => parse_aliquota_ipm(a)?,
        None => ("0,00".to_owned(), 0),
    };

    let mut root_children = Vec::new();
    if ambiente == Ambiente::Homologacao {
        root_children.push(tag("nfse_teste", &[], TagContent::Text("1")));
    }

    let identificador = format!("RPS-{}-{}", r.serie.trim(), r.numero);
    root_children.push(tag("identificador", &[], TagContent::Text(&identificador)));

    // Bloco <nf>
    let mut nf_children = vec![
        tag("data_fato_gerador", &[], TagContent::Text(&data_fato)),
        tag(
            "valor_total",
            &[],
            TagContent::Text(&centavos_virgula(s.valor_centavos)),
        ),
    ];
    let desconto_total = s
        .desconto_condicionado_centavos
        .saturating_add(s.desconto_incondicionado_centavos);
    if desconto_total > 0 {
        nf_children.push(tag(
            "valor_desconto",
            &[],
            TagContent::Text(&centavos_virgula(desconto_total)),
        ));
    }
    if s.valor_ir_centavos > 0 {
        nf_children.push(tag(
            "valor_ir",
            &[],
            TagContent::Text(&centavos_virgula(s.valor_ir_centavos)),
        ));
    }
    if s.valor_inss_centavos > 0 {
        nf_children.push(tag(
            "valor_inss",
            &[],
            TagContent::Text(&centavos_virgula(s.valor_inss_centavos)),
        ));
    }
    if s.valor_csll_centavos > 0 {
        nf_children.push(tag(
            "valor_contribuicao_social",
            &[],
            TagContent::Text(&centavos_virgula(s.valor_csll_centavos)),
        ));
    }
    if s.valor_pis_centavos > 0 {
        nf_children.push(tag(
            "valor_pis",
            &[],
            TagContent::Text(&centavos_virgula(s.valor_pis_centavos)),
        ));
    }
    if s.valor_cofins_centavos > 0 {
        nf_children.push(tag(
            "valor_cofins",
            &[],
            TagContent::Text(&centavos_virgula(s.valor_cofins_centavos)),
        ));
    }
    if let Some(obs) = r
        .outras_informacoes
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        nf_children.push(tag("observacao", &[], TagContent::Text(obs)));
    }
    if s.ibscbs.is_some() {
        let localidade = s
            .municipio_incidencia
            .as_deref()
            .or(s.c_mun_prestacao.as_deref())
            .unwrap_or(&e.c_mun);
        nf_children.push(tag(
            "IBSCBS",
            &[],
            TagContent::Children(vec![tag(
                "cLocalidadeIncid",
                &[],
                TagContent::Text(localidade),
            )]),
        ));
    }
    root_children.push(tag("nf", &[], TagContent::Children(nf_children)));

    // Bloco <prestador>
    root_children.push(tag(
        "prestador",
        &[],
        TagContent::Children(vec![
            tag("cpfcnpj", &[], TagContent::Text(&cnpj_prest)),
            tag("cidade", &[], TagContent::Text(codigo_tom_prestador)),
        ]),
    ));

    // Bloco <tomador>
    if let Some(doc_raw) = r.tomador.doc.as_deref() {
        let doc = digits(doc_raw);
        let tipo = if doc.len() == 11 { "F" } else { "J" };
        let mut tom_children = vec![
            tag("tipo", &[], TagContent::Text(tipo)),
            tag("cpfcnpj", &[], TagContent::Text(&doc)),
        ];
        if let Some(nome) = r.tomador.razao_social.as_deref() {
            tom_children.push(tag("nome_razao_social", &[], TagContent::Text(nome)));
        }
        if let Some(end) = &r.tomador.endereco {
            tom_children.push(tag("logradouro", &[], TagContent::Text(&end.logradouro)));
            tom_children.push(tag("numero_residencia", &[], TagContent::Text(&end.numero)));
            if let Some(cpl) = end.complemento.as_deref() {
                tom_children.push(tag("complemento", &[], TagContent::Text(cpl)));
            }
            tom_children.push(tag("bairro", &[], TagContent::Text(&end.bairro)));
            let cidade_tom = codigo_tom_tomador
                .or_else(|| codigo_tom_por_ibge(&end.c_mun))
                .unwrap_or(&end.c_mun);
            tom_children.push(tag("cidade", &[], TagContent::Text(cidade_tom)));
            tom_children.push(tag("cep", &[], TagContent::Text(&digits(&end.cep))));
        }
        if let Some(email) = r.tomador.email.as_deref() {
            tom_children.push(tag("email", &[], TagContent::Text(email)));
        }
        root_children.push(tag("tomador", &[], TagContent::Children(tom_children)));
    }

    // Bloco <itens><lista>
    let c_mun_prest = s.c_mun_prestacao.as_deref().unwrap_or(&e.c_mun);
    let tributa_prestador = if c_mun_prest == e.c_mun { "1" } else { "0" };
    // NTE 35/2021 p. 12: aceita código TOM ou IBGE em <codigo_local_prestacao_servico>.
    let cod_local = codigo_tom_por_ibge(c_mun_prest).unwrap_or(c_mun_prest);
    let sit_trib =
        situacao_tributaria_ipm(s.iss_retido, s.exigibilidade_iss, s.valor_deducoes_centavos);

    let mut lista_children = vec![
        tag(
            "tributa_municipio_prestador",
            &[],
            TagContent::Text(tributa_prestador),
        ),
        tag(
            "codigo_local_prestacao_servico",
            &[],
            TagContent::Text(cod_local),
        ),
    ];
    if let Some(nbs) = s.nbs.as_deref() {
        lista_children.push(tag("codigo_nbs", &[], TagContent::Text(nbs)));
    }
    lista_children.push(tag(
        "codigo_item_lista_servico",
        &[],
        TagContent::Text(&item_limpo),
    ));
    if let Some(ativ) = s.cod_tributacao_municipio.as_deref() {
        lista_children.push(tag("codigo_atividade", &[], TagContent::Text(ativ)));
    }
    lista_children.push(tag("descritivo", &[], TagContent::Text(&s.discriminacao)));
    lista_children.push(tag(
        "aliquota_item_lista_servico",
        &[],
        TagContent::Text(&aliq_fmt),
    ));
    lista_children.push(tag("situacao_tributaria", &[], TagContent::Text(sit_trib)));
    lista_children.push(tag(
        "valor_tributavel",
        &[],
        TagContent::Text(&centavos_virgula(s.valor_centavos)),
    ));
    if s.valor_deducoes_centavos > 0 {
        lista_children.push(tag(
            "valor_deducao",
            &[],
            TagContent::Text(&centavos_virgula(s.valor_deducoes_centavos)),
        ));
    }
    if s.iss_retido {
        let base_iss = s
            .valor_centavos
            .saturating_sub(s.valor_deducoes_centavos)
            .saturating_sub(s.desconto_incondicionado_centavos);
        let valor_issrf = calcular_iss_centavos_abnt(base_iss, aliq_cent);
        if valor_issrf > 0 {
            lista_children.push(tag(
                "valor_issrf",
                &[],
                TagContent::Text(&centavos_virgula(valor_issrf)),
            ));
        }
    }
    if s.desconto_incondicionado_centavos > 0 {
        lista_children.push(tag(
            "valor_desconto_incondicional",
            &[],
            TagContent::Text(&centavos_virgula(s.desconto_incondicionado_centavos)),
        ));
    }
    root_children.push(tag(
        "itens",
        &[],
        TagContent::Children(vec![tag(
            "lista",
            &[],
            TagContent::Children(lista_children),
        )]),
    ));

    // Bloco opcional <IBSCBS> (NTE 122/2025 §5.1)
    if let Some(ibs) = &s.ibscbs {
        let mut ibs_children = Vec::new();
        ibs_children.push(tag(
            "finNFSe",
            &[],
            TagContent::Text(ibs.fin_nfse.as_deref().unwrap_or("0")),
        ));
        ibs_children.push(tag(
            "indFinal",
            &[],
            TagContent::Text(ibs.ind_final.as_deref().unwrap_or("0")),
        ));
        if let Some(c_ind_op) = ibs.c_ind_op.as_deref().or(s.c_ind_op.as_deref()) {
            ibs_children.push(tag("cIndOp", &[], TagContent::Text(c_ind_op)));
        }
        let cst = ibs.cst.as_deref();
        let c_class = ibs.c_class_trib.as_deref().or(s.c_class_trib.as_deref());
        if cst.is_some() || c_class.is_some() {
            let mut g_children = Vec::new();
            if let Some(c) = cst {
                g_children.push(tag("CST", &[], TagContent::Text(c)));
            }
            if let Some(cc) = c_class {
                g_children.push(tag("cClassTrib", &[], TagContent::Text(cc)));
            }
            ibs_children.push(tag(
                "valores",
                &[],
                TagContent::Children(vec![tag(
                    "trib",
                    &[],
                    TagContent::Children(vec![tag(
                        "gIBSCBS",
                        &[],
                        TagContent::Children(g_children),
                    )]),
                )]),
            ));
        }
        root_children.push(tag("IBSCBS", &[], TagContent::Children(ibs_children)));
    }

    let attrs: &[(&str, &str)] = if assinar_id_nota {
        &[("id", "nota")]
    } else {
        &[]
    };
    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>{}",
        tag("nfse", attrs, TagContent::Children(root_children))
    ))
}

/// Monta o XML `<nfse>` de cancelamento no leiaute IPM (NTE 35/2021 §4.2, Tabela 5).
pub fn build_cancelamento_xml(
    input: &CancelInput,
    cnpj: &str,
    codigo_tom_prestador: &str,
    serie_nfse: Option<&str>,
    assinar_id_nota: bool,
) -> Result<String> {
    let numero = digits(&input.numero_nfse);
    if numero.is_empty() {
        return Err(MunError::Validacao(
            "numero_nfse é obrigatório para cancelamento IPM".into(),
        ));
    }
    let cnpj_limpo = digits(cnpj);
    if cnpj_limpo.is_empty() {
        return Err(MunError::Validacao(
            "ctx.cnpj é obrigatório para cancelamento IPM".into(),
        ));
    }
    let motivo = input.motivo.trim();
    if motivo.is_empty() {
        return Err(MunError::Validacao(
            "motivo é obrigatório para cancelamento IPM".into(),
        ));
    }

    let mut nf_children = vec![tag("numero", &[], TagContent::Text(&numero))];
    if let Some(serie) = serie_nfse.map(str::trim).filter(|s| !s.is_empty()) {
        nf_children.push(tag("serie_nfse", &[], TagContent::Text(serie)));
    }
    nf_children.push(tag("situacao", &[], TagContent::Text("C")));
    nf_children.push(tag("observacao", &[], TagContent::Text(motivo)));

    let prestador = tag(
        "prestador",
        &[],
        TagContent::Children(vec![
            tag("cpfcnpj", &[], TagContent::Text(&cnpj_limpo)),
            tag("cidade", &[], TagContent::Text(codigo_tom_prestador)),
        ]),
    );
    let attrs: &[(&str, &str)] = if assinar_id_nota {
        &[("id", "nota")]
    } else {
        &[]
    };
    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>{}",
        tag(
            "nfse",
            attrs,
            TagContent::Children(vec![
                tag("nf", &[], TagContent::Children(nf_children)),
                prestador,
            ])
        )
    ))
}

/// Monta o XML `<nfse><pesquisa>` de consulta IPM (NTE 35/2021 §4.5.1 e §4.5.2).
///
/// - Se `chave_ou_numero` contiver `|` no formato `"numero|serie"` ou
///   `"numero|serie|cadastro"`, usa pesquisa por número, série e cadastro econômico (§4.5.2).
/// - Caso contrário, consulta pelo `<codigo_autenticidade>` (§4.5.1).
pub fn build_consulta_xml(chave_ou_numero: &str, cadastro_padrao: Option<&str>) -> Result<String> {
    let valor = chave_ou_numero.trim();
    if valor.is_empty() {
        return Err(MunError::Validacao(
            "código de autenticidade ou número|série é obrigatório para consulta IPM".into(),
        ));
    }
    let pesquisa_children = if valor.contains('|') {
        let partes: Vec<&str> = valor.split('|').collect();
        let numero = partes.first().copied().unwrap_or("").trim();
        let serie = partes.get(1).copied().unwrap_or("1").trim();
        let cadastro = partes
            .get(2)
            .copied()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| cadastro_padrao.map(str::trim).filter(|s| !s.is_empty()))
            .ok_or_else(|| {
                MunError::Validacao(
                    "cadastro econômico (ctx.inscricao_municipal ou terceiro segmento) é obrigatório para consulta IPM por número"
                        .into(),
                )
            })?;
        if numero.is_empty() {
            return Err(MunError::Validacao(
                "número da NFS-e não informado na consulta IPM".into(),
            ));
        }
        vec![
            tag("numero", &[], TagContent::Text(numero)),
            tag("serie_nfse", &[], TagContent::Text(serie)),
            tag("cadastro", &[], TagContent::Text(cadastro)),
        ]
    } else {
        vec![tag("codigo_autenticidade", &[], TagContent::Text(valor))]
    };

    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>{}",
        tag(
            "nfse",
            &[],
            TagContent::Children(vec![tag(
                "pesquisa",
                &[],
                TagContent::Children(pesquisa_children)
            )])
        )
    ))
}

/// Codifica o corpo HTTP `multipart/form-data` com o campo `xml` exigido pelo
/// Web Service IPM (NTE 35/2021 §3.4 e §3.5, Figura 3).
fn montar_multipart_xml(xml: &str) -> (String, String) {
    let boundary = "----fiscalbrIpmBoundary7e9a3c1f";
    let body = format!(
        "--{boundary}\r\n\
Content-Disposition: form-data; name=\"xml\"; filename=\"nfse.xml\"\r\n\
Content-Type: text/xml; charset=utf-8\r\n\
\r\n\
{xml}\r\n\
--{boundary}--\r\n"
    );
    (format!("multipart/form-data; boundary={boundary}"), body)
}

/// Extrai o cabeçalho `Authorization: Basic ...` das credenciais do contexto
/// sem nunca expor usuário ou senha nas mensagens de erro.
fn header_basic_auth(ctx: &ProviderCtx) -> Result<String> {
    let cred = ctx
        .credenciais
        .as_ref()
        .ok_or(MunError::CredenciaisAusentes(
            "IPM exige credenciais.usuario e credenciais.senha",
        ))?;
    let usuario = cred
        .usuario
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(MunError::CredenciaisAusentes(
            "IPM exige credenciais.usuario",
        ))?;
    let senha = cred
        .senha
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or(MunError::CredenciaisAusentes("IPM exige credenciais.senha"))?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(format!("{usuario}:{senha}"));
    Ok(format!("Basic {b64}"))
}

/// Envia um XML ao Web Service IPM via HTTP POST `multipart/form-data`.
///
/// Para operações de escrita (`identificador_envio = Some(...)`), falhas de rede
/// após o estabelecimento da conexão ou HTTP 5xx sem retorno estruturado geram
/// [`MunError::EnvioIncerto`] sem reenvio automático.
async fn post_ipm(
    ctx: &ProviderCtx,
    endpoint: &str,
    xml: &str,
    identificador_envio: Option<&str>,
) -> Result<(u16, String)> {
    let auth = header_basic_auth(ctx)?;
    let http = ctx.http_client()?;
    let url = ctx.resolver_endpoint(endpoint);
    let (content_type, multipart_body) = montar_multipart_xml(xml);

    let resp = http
        .post(url)
        .header("Authorization", auth)
        .header("Content-Type", content_type)
        .header("Accept", "application/xml, text/xml")
        .body(multipart_body)
        .send()
        .await
        .map_err(|e| match identificador_envio {
            Some(id) if !e.is_connect() => MunError::EnvioIncerto {
                identificador: id.to_owned(),
                motivo: format!("falha de rede após envio: {e}"),
            },
            _ => MunError::Transporte(format!("IPM HTTP: {e}")),
        })?;

    let status = resp.status().as_u16();
    let body = resp.text().await.map_err(|e| match identificador_envio {
        Some(id) => MunError::EnvioIncerto {
            identificador: id.to_owned(),
            motivo: format!("falha ao ler resposta após envio: {e}"),
        },
        None => MunError::Transporte(format!("IPM leitura resposta: {e}")),
    })?;

    if status >= 500
        && let Some(id) = identificador_envio
        && !body.contains("<retorno")
        && !body.contains("<mensagem")
    {
        return Err(MunError::EnvioIncerto {
            identificador: id.to_owned(),
            motivo: format!("HTTP {status}"),
        });
    }

    Ok((status, body))
}

/// Faz o parsing estruturado (`quick-xml`) do XML de retorno IPM (NTE 35/2021 §3.3, §4.6 e §4.7).
///
/// Acumula o conteúdo completo de cada elemento até `Event::End` (resolvendo
/// entidades nomeadas/numéricas e CDATA) e retorna `Err(MunError::Xml)` quando
/// o XML está malformado, truncado ou sem elementos em resposta HTTP 2xx.
///
/// No modo de teste (`<nfse_teste>1</nfse_teste>`, NTE 35/2021 §4.8), quando
/// o servidor responde `"NFS-e válida para emissão."` sem `<numero_nfse>`, o
/// retorno nunca é marcado como [`Status::Autorizado`] (devolve
/// [`Status::Rejeitado`] com `numero_nfse: None` e o texto oficial em `motivo`).
pub fn parse_retorno_ipm(
    http_status: u16,
    body: &str,
    operacao_cancelamento: bool,
    numero_cancelado: Option<&str>,
) -> Result<EmitOutput> {
    let mut reader = Reader::from_str(body);
    reader.config_mut().trim_text(false);

    let mut path: Vec<String> = Vec::new();
    let mut text_stack: Vec<String> = Vec::new();
    let mut buf = Vec::new();
    let mut viu_elemento = false;

    let mut numero_nfse: Option<String> = None;
    let mut data_nfse: Option<String> = None;
    let mut hora_nfse: Option<String> = None;
    let mut situacao_codigo: Option<String> = None;
    let mut link_nfse: Option<String> = None;
    let mut cod_verificador: Option<String> = None;
    let mut mensagens_raw: Vec<String> = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                viu_elemento = true;
                path.push(local_name(e.name().as_ref()));
                text_stack.push(String::new());
            }
            Ok(Event::Empty(_)) => {
                viu_elemento = true;
            }
            Ok(Event::Text(ref e)) => {
                let decoded = e
                    .decode()
                    .map_err(|err| MunError::Xml(format!("texto XML IPM inválido: {err}")))?;
                if let Some(cur) = text_stack.last_mut() {
                    cur.push_str(&decoded);
                }
            }
            Ok(Event::GeneralRef(ref e)) => {
                let ent = e
                    .decode()
                    .map_err(|err| MunError::Xml(format!("entidade XML IPM inválida: {err}")))?;
                if let Some(cur) = text_stack.last_mut() {
                    cur.push_str(&resolver_referencia_xml(&ent));
                }
            }
            Ok(Event::CData(ref e)) => {
                let decoded = std::str::from_utf8(e.as_ref())
                    .map_err(|err| MunError::Xml(format!("CDATA XML IPM inválido: {err}")))?;
                if let Some(cur) = text_stack.last_mut() {
                    cur.push_str(decoded);
                }
            }
            Ok(Event::End(_)) => {
                let current = path.pop().unwrap_or_default();
                let raw_val = text_stack.pop().unwrap_or_default();
                let val = raw_val.trim();
                if !val.is_empty() {
                    let parent = path.last().map(String::as_str).unwrap_or("");
                    match (parent, current.as_str()) {
                        ("mensagem", "codigo") => mensagens_raw.push(val.to_owned()),
                        (_, "numero_nfse") => numero_nfse = Some(val.to_owned()),
                        (_, "data_nfse") => data_nfse = Some(val.to_owned()),
                        (_, "hora_nfse") => hora_nfse = Some(val.to_owned()),
                        (_, "situacao_codigo_nfse") => situacao_codigo = Some(val.to_owned()),
                        (_, "link_nfse") if val.starts_with("http") => {
                            link_nfse = Some(val.to_owned());
                        }
                        (_, "cod_verificador_autenticidade") => {
                            cod_verificador = Some(val.to_owned());
                        }
                        _ => {}
                    }
                }
            }
            Ok(Event::Eof) => {
                if !path.is_empty() {
                    return Err(MunError::Xml(format!(
                        "XML de retorno IPM truncado (elementos sem fechamento: {})",
                        path.join("/")
                    )));
                }
                break;
            }
            Err(err) => {
                return Err(MunError::Xml(format!(
                    "XML de retorno IPM malformado: {err}"
                )));
            }
            _ => {}
        }
        buf.clear();
    }

    let ok_http = (200..300).contains(&http_status);
    if ok_http && !viu_elemento {
        return Err(MunError::Xml(
            "resposta HTTP 2xx do IPM sem elementos XML válidos".into(),
        ));
    }

    let mut erros: Vec<MensagemRetorno> = Vec::new();
    let mut sucesso_explicito = false;
    let mut validacao_teste: Option<String> = None;
    for raw_msg in &mensagens_raw {
        let (cod, desc) = parse_mensagem_ipm(raw_msg);
        let lower = raw_msg.to_ascii_lowercase();
        if lower.contains("válida para emissão") || lower.contains("valida para emissao") {
            validacao_teste = Some(raw_msg.trim().to_owned());
        } else if cod == "00001" || cod == "01" || cod == "1" {
            sucesso_explicito = true;
        } else {
            erros.push(MensagemRetorno {
                codigo: cod,
                mensagem: desc,
                correcao: None,
            });
        }
    }

    let data_emissao = match (data_nfse, hora_nfse) {
        (Some(d), Some(h)) => Some(format!("{d} {h}")),
        (Some(d), None) => Some(d),
        _ => None,
    };

    if operacao_cancelamento {
        let cancelada = ok_http
            && erros.is_empty()
            && (sucesso_explicito || situacao_codigo.as_deref() == Some("2"));
        if cancelada {
            return Ok(EmitOutput {
                status: Status::Cancelado,
                numero_nfse: numero_nfse.or_else(|| numero_cancelado.map(str::to_owned)),
                codigo_verificacao: cod_verificador,
                protocolo: None,
                data_emissao,
                xml: Some(body.to_owned()),
                motivo: None,
                link: link_nfse,
                raw: body.to_owned(),
            });
        }
        return Ok(EmitOutput {
            status: Status::Rejeitado,
            numero_nfse: numero_nfse.or_else(|| numero_cancelado.map(str::to_owned)),
            codigo_verificacao: cod_verificador,
            protocolo: None,
            data_emissao,
            xml: None,
            motivo: formatar_mensagens(&erros).or_else(|| Some(body.chars().take(500).collect())),
            link: None,
            raw: body.to_owned(),
        });
    }

    if ok_http && erros.is_empty() && numero_nfse.is_some() {
        let status = if situacao_codigo.as_deref() == Some("2") {
            Status::Cancelado
        } else {
            Status::Autorizado
        };
        return Ok(EmitOutput {
            status,
            numero_nfse,
            codigo_verificacao: cod_verificador,
            protocolo: None,
            data_emissao,
            xml: Some(body.to_owned()),
            motivo: None,
            link: link_nfse,
            raw: body.to_owned(),
        });
    }

    if ok_http
        && erros.is_empty()
        && let Some(msg_teste) = validacao_teste
    {
        return Ok(EmitOutput {
            status: Status::Rejeitado,
            numero_nfse: None,
            codigo_verificacao: cod_verificador,
            protocolo: None,
            data_emissao,
            xml: None,
            motivo: Some(msg_teste),
            link: None,
            raw: body.to_owned(),
        });
    }

    Ok(EmitOutput {
        status: Status::Rejeitado,
        numero_nfse,
        codigo_verificacao: cod_verificador,
        protocolo: None,
        data_emissao,
        xml: None,
        motivo: formatar_mensagens(&erros).or_else(|| Some(body.chars().take(500).collect())),
        link: None,
        raw: body.to_owned(),
    })
}

/// Separa mensagens IPM no formato `"00132 - Usuário ou Senha inválidos!"`.
fn parse_mensagem_ipm(texto: &str) -> (String, String) {
    if let Some((cod, desc)) = texto.split_once(" - ") {
        let c = cod.trim();
        if !c.is_empty() && c.bytes().all(|b| b.is_ascii_digit()) {
            return (c.to_owned(), desc.trim().to_owned());
        }
    }
    (String::new(), texto.trim().to_owned())
}

fn local_name(raw: &[u8]) -> String {
    let s = std::str::from_utf8(raw).unwrap_or_default();
    match s.rsplit_once(':') {
        Some((_, local)) => local.to_owned(),
        None => s.to_owned(),
    }
}

/// Assina `<nfse id="nota">` com XMLDSig RSA-SHA1 quando há certificado no contexto
/// (NTE 35/2021 §4.10).
fn assinar_se_certificado(xml: String, ctx: &ProviderCtx) -> Result<String> {
    if ctx.pfx_der.is_empty() {
        return Ok(xml);
    }
    let cert = fiscal_crypto::certificate::load_certificate(&ctx.pfx_der, &ctx.senha)
        .map_err(|e| MunError::Assinatura(format!("certificado IPM: {e}")))?;
    sign_abrasf_element_with_algorithm(
        &xml,
        &cert.private_key,
        &cert.certificate,
        "nfse",
        "nfse",
        SignatureAlgorithm::Sha1,
    )
    .map_err(|e| MunError::Assinatura(format!("assinatura IPM: {e}")))
}

#[async_trait::async_trait]
impl MunicipalProvider for Ipm {
    fn nome(&self) -> &'static str {
        "IPM"
    }

    fn versao(&self) -> &'static str {
        "2.9"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        Self::caps()
    }

    fn municipios(&self) -> &'static [&'static str] {
        &["4104808", "4214805", "4218202"]
    }

    async fn emitir(&self, input: &EmitInput, ctx: &ProviderCtx) -> Result<EmitOutput> {
        let endpoint = validar_e_resolver_endpoint_ipm(Some(&input.emitente.c_mun), ctx)?;
        let tom = resolver_tom_prestador(ctx, Some(&input.emitente.c_mun))?;
        let assinar = !ctx.pfx_der.is_empty();
        let xml = build_emissao_xml(input, ctx.ambiente, &tom, None, assinar)?;
        let xml = assinar_se_certificado(xml, ctx)?;
        let id_envio = format!("RPS-{}-{}", input.rps.serie.trim(), input.rps.numero);
        let (status, body) = post_ipm(ctx, &endpoint, &xml, Some(&id_envio)).await?;
        parse_retorno_ipm(status, &body, false, None).map_err(|e| MunError::EnvioIncerto {
            identificador: id_envio,
            motivo: format!("resposta ilegível após envio: {e}"),
        })
    }

    async fn consultar(&self, chave_ou_numero: &str, ctx: &ProviderCtx) -> Result<EmitOutput> {
        let endpoint = validar_e_resolver_endpoint_ipm(ctx.codigo_municipio.as_deref(), ctx)?;
        let xml = build_consulta_xml(chave_ou_numero, ctx.inscricao_municipal.as_deref())?;
        let (status, body) = post_ipm(ctx, &endpoint, &xml, None).await?;
        parse_retorno_ipm(status, &body, false, None)
    }

    async fn cancelar(&self, input: &CancelInput, ctx: &ProviderCtx) -> Result<EmitOutput> {
        if ctx.ambiente == Ambiente::Homologacao
            && ctx
                .endpoint_override
                .as_deref()
                .map(str::trim)
                .is_none_or(str::is_empty)
        {
            return Err(MunError::Validacao(
                "cancelamento IPM em homologação exige ProviderCtx::endpoint_override \
                 (a NTE 35/2021 §4.2 e §4.8 não prevê <nfse_teste> no cancelamento)"
                    .into(),
            ));
        }
        let ibge = ctx
            .codigo_municipio
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let endpoint = validar_e_resolver_endpoint_ipm(ibge, ctx)?;
        let tom = resolver_tom_prestador(ctx, ibge)?;
        let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
            MunError::Validacao("ctx.cnpj é obrigatório para cancelamento IPM".into())
        })?;
        let assinar = !ctx.pfx_der.is_empty();
        let xml = build_cancelamento_xml(input, cnpj, &tom, None, assinar)?;
        let xml = assinar_se_certificado(xml, ctx)?;
        let id_envio = format!("NFSE-{}", input.numero_nfse.trim());
        let (status, body) = post_ipm(ctx, &endpoint, &xml, Some(&id_envio)).await?;
        parse_retorno_ipm(status, &body, true, Some(&input.numero_nfse)).map_err(|e| {
            MunError::EnvioIncerto {
                identificador: id_envio,
                motivo: format!("resposta ilegível após cancelamento: {e}"),
            }
        })
    }
}
