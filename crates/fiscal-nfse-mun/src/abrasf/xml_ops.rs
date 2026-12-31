//! Builders XML para operações ABRASF complementares:
//! `CancelarNfse`, `SubstituirNfse`, `ConsultarLoteRps`, `ConsultarSituacaoLoteRps`,
//! `ConsultarNfsePorRps`, `ConsultarNfsePorFaixa`, `ConsultarNfseServicoPrestado` e
//! `ConsultarNfseServicoTomado`.

use fiscal_core::xml_utils::{TagContent, tag};

use crate::abrasf::profile::AbrasfProfile;
use crate::abrasf::xml_rps::{
    build_identificacao_prestador, build_rps_declaracao, digits, wrap_root,
};
use crate::error::{MunError, Result};
use crate::model::{
    CancelInput, ConsultaFaixaInput, ConsultaPeriodoInput, ConsultaRpsInput, SubstituirInput,
};

/// Monta `<Pedido>...</Pedido>` de cancelamento ABRASF (usado tanto em `CancelarNfse`
/// quanto dentro de `SubstituirNfse`).
pub(crate) fn build_pedido_cancelamento(
    input: &CancelInput,
    cnpj: &str,
    im: Option<&str>,
    c_mun: &str,
    profile: &AbrasfProfile,
) -> Result<String> {
    let num = digits(&input.numero_nfse);
    if num.is_empty() {
        return Err(MunError::Validacao(
            "numero_nfse é obrigatório para cancelamento".into(),
        ));
    }
    let cnpj_limpo = digits(cnpj);
    if cnpj_limpo.is_empty() {
        return Err(MunError::Validacao(
            "CNPJ do prestador é obrigatório para cancelamento".into(),
        ));
    }

    let mut ident = vec![tag("Numero", &[], TagContent::Text(&num))];
    if profile.versao.e_v1() {
        ident.push(tag("Cnpj", &[], TagContent::Text(&cnpj_limpo)));
    } else {
        ident.push(tag(
            "CpfCnpj",
            &[],
            TagContent::Children(vec![tag("Cnpj", &[], TagContent::Text(&cnpj_limpo))]),
        ));
    }
    if let Some(im) = im {
        ident.push(tag("InscricaoMunicipal", &[], TagContent::Text(im)));
    }
    ident.push(tag("CodigoMunicipio", &[], TagContent::Text(c_mun)));

    let mut inf = vec![tag("IdentificacaoNfse", &[], TagContent::Children(ident))];
    let cod = input.codigo_motivo.as_deref().unwrap_or("1");
    inf.push(tag("CodigoCancelamento", &[], TagContent::Text(cod)));

    let id = format!("canc{num}");
    let inf_pedido = tag(
        "InfPedidoCancelamento",
        &[("Id", &id)],
        TagContent::Children(inf),
    );
    Ok(tag("Pedido", &[], TagContent::Children(vec![inf_pedido])))
}

/// Monta `<CancelarNfseEnvio>` não assinado.
pub fn build_cancelar_nfse(
    input: &CancelInput,
    cnpj: &str,
    im: Option<&str>,
    c_mun: &str,
    profile: &AbrasfProfile,
) -> Result<String> {
    let pedido = build_pedido_cancelamento(input, cnpj, im, c_mun, profile)?;
    Ok(wrap_root("CancelarNfseEnvio", vec![pedido], profile))
}

/// Monta `<SubstituirNfseEnvio>` não assinado.
pub fn build_substituir_nfse(input: &SubstituirInput, profile: &AbrasfProfile) -> Result<String> {
    let e = &input.rps_substituto.emitente;
    let pedido = build_pedido_cancelamento(
        &input.cancelamento,
        &e.cnpj,
        e.im.as_deref(),
        &e.c_mun,
        profile,
    )?;
    let rps = build_rps_declaracao(e, &input.rps_substituto.rps, profile)?;
    let id = format!("subst{}", digits(&input.cancelamento.numero_nfse));
    let subst = tag(
        "SubstituicaoNfse",
        &[("Id", &id)],
        TagContent::Children(vec![pedido, rps]),
    );
    Ok(wrap_root("SubstituirNfseEnvio", vec![subst], profile))
}

/// Monta `<ConsultarLoteRpsEnvio>`.
pub fn build_consultar_lote_rps(
    cnpj: &str,
    im: Option<&str>,
    protocolo: &str,
    profile: &AbrasfProfile,
) -> Result<String> {
    if protocolo.trim().is_empty() {
        return Err(MunError::Validacao("protocolo não pode ser vazio".into()));
    }
    let prestador = build_identificacao_prestador(cnpj, im);
    Ok(wrap_root(
        "ConsultarLoteRpsEnvio",
        vec![
            prestador,
            tag("Protocolo", &[], TagContent::Text(protocolo.trim())),
        ],
        profile,
    ))
}

/// Monta `<ConsultarSituacaoLoteRpsEnvio>` (presente na ABRASF 1.00 e provedores compatíveis).
pub fn build_consultar_situacao_lote_rps(
    cnpj: &str,
    im: Option<&str>,
    protocolo: &str,
    profile: &AbrasfProfile,
) -> Result<String> {
    if protocolo.trim().is_empty() {
        return Err(MunError::Validacao("protocolo não pode ser vazio".into()));
    }
    let prestador = build_identificacao_prestador(cnpj, im);
    Ok(wrap_root(
        "ConsultarSituacaoLoteRpsEnvio",
        vec![
            prestador,
            tag("Protocolo", &[], TagContent::Text(protocolo.trim())),
        ],
        profile,
    ))
}

/// Monta `<ConsultarNfseRpsEnvio>`.
pub fn build_consultar_nfse_por_rps(
    input: &ConsultaRpsInput,
    cnpj: &str,
    im: Option<&str>,
    profile: &AbrasfProfile,
) -> Result<String> {
    let ident_rps = tag(
        "IdentificacaoRps",
        &[],
        TagContent::Children(vec![
            tag("Numero", &[], TagContent::Text(&input.numero.to_string())),
            tag("Serie", &[], TagContent::Text(&input.serie)),
            tag("Tipo", &[], TagContent::Text(&input.tipo.to_string())),
        ]),
    );
    let prestador = build_identificacao_prestador(cnpj, im);
    Ok(wrap_root(
        "ConsultarNfseRpsEnvio",
        vec![ident_rps, prestador],
        profile,
    ))
}

/// Monta `<ConsultarNfseFaixaEnvio>`.
pub fn build_consultar_nfse_por_faixa(
    input: &ConsultaFaixaInput,
    cnpj: &str,
    im: Option<&str>,
    profile: &AbrasfProfile,
) -> Result<String> {
    let prestador = build_identificacao_prestador(cnpj, im);
    let mut faixa_children = vec![tag(
        "NumeroNfseInicial",
        &[],
        TagContent::Text(&input.numero_inicial.to_string()),
    )];
    if let Some(fim) = input.numero_final {
        faixa_children.push(tag(
            "NumeroNfseFinal",
            &[],
            TagContent::Text(&fim.to_string()),
        ));
    }
    let faixa = tag("Faixa", &[], TagContent::Children(faixa_children));
    let pagina = tag(
        "Pagina",
        &[],
        TagContent::Text(&input.pagina.max(1).to_string()),
    );
    Ok(wrap_root(
        "ConsultarNfseFaixaEnvio",
        vec![prestador, faixa, pagina],
        profile,
    ))
}

/// Monta `<ConsultarNfseServicoPrestadoEnvio>`.
pub fn build_consultar_nfse_servico_prestado(
    input: &ConsultaPeriodoInput,
    cnpj: &str,
    im: Option<&str>,
    profile: &AbrasfProfile,
) -> Result<String> {
    let prestador = build_identificacao_prestador(cnpj, im);
    let periodo = tag(
        "PeriodoEmissao",
        &[],
        TagContent::Children(vec![
            tag(
                "DataInicial",
                &[],
                TagContent::Text(&profile.formatar_data(&input.data_inicial)),
            ),
            tag(
                "DataFinal",
                &[],
                TagContent::Text(&profile.formatar_data(&input.data_final)),
            ),
        ]),
    );
    let pagina = tag(
        "Pagina",
        &[],
        TagContent::Text(&input.pagina.max(1).to_string()),
    );
    Ok(wrap_root(
        "ConsultarNfseServicoPrestadoEnvio",
        vec![prestador, periodo, pagina],
        profile,
    ))
}

/// Monta `<ConsultarNfseServicoTomadoEnvio>`.
pub fn build_consultar_nfse_servico_tomado(
    input: &ConsultaPeriodoInput,
    cnpj: &str,
    im: Option<&str>,
    profile: &AbrasfProfile,
) -> Result<String> {
    let mut consulente_children = vec![tag(
        "CpfCnpj",
        &[],
        TagContent::Children(vec![tag("Cnpj", &[], TagContent::Text(&digits(cnpj)))]),
    )];
    if let Some(im) = im {
        consulente_children.push(tag("InscricaoMunicipal", &[], TagContent::Text(im)));
    }
    let consulente = tag("Consulente", &[], TagContent::Children(consulente_children));
    let periodo = tag(
        "PeriodoEmissao",
        &[],
        TagContent::Children(vec![
            tag(
                "DataInicial",
                &[],
                TagContent::Text(&profile.formatar_data(&input.data_inicial)),
            ),
            tag(
                "DataFinal",
                &[],
                TagContent::Text(&profile.formatar_data(&input.data_final)),
            ),
        ]),
    );
    let pagina = tag(
        "Pagina",
        &[],
        TagContent::Text(&input.pagina.max(1).to_string()),
    );
    Ok(wrap_root(
        "ConsultarNfseServicoTomadoEnvio",
        vec![consulente, periodo, pagina],
        profile,
    ))
}
