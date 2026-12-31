//! Builders XML de emissão ABRASF (`GerarNfse`, `EnviarLoteRps`, `EnviarLoteRpsSincrono`),
//! parametrizados por [`AbrasfProfile`] para suportar as versões `1.00` a `2.04`.

use fiscal_core::xml_utils::{TagContent, tag};

use crate::abrasf::profile::AbrasfProfile;
use crate::error::{MunError, Result};
use crate::model::{
    ConstrucaoCivil, EmitInput, Emitente, Endereco, Intermediario, LoteInput, Rps, Tomador,
};

/// Formata centavos inteiros (`i64`) em decimal com duas casas (ex.: `10050` → `"100.50"`).
pub(crate) fn centavos(v: i64) -> String {
    if v < 0 {
        let abs = v.unsigned_abs();
        format!("-{}.{:02}", abs / 100, abs % 100)
    } else {
        format!("{}.{:02}", v / 100, v % 100)
    }
}

/// Filtra apenas dígitos ASCII de um documento/código.
pub(crate) fn digits(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// Envolve o conteúdo no elemento raiz respeitando `namespace_qualificado`.
pub(crate) fn wrap_root(nome: &str, children: Vec<String>, profile: &AbrasfProfile) -> String {
    if profile.namespace_qualificado {
        tag(
            &format!("nfse:{nome}"),
            &[("xmlns:nfse", profile.namespace_xml)],
            TagContent::Children(children),
        )
    } else {
        tag(
            nome,
            &[("xmlns", profile.namespace_xml)],
            TagContent::Children(children),
        )
    }
}

/// Nome efetivo da tag raiz (para assinatura quando o pai é o elemento raiz).
pub(crate) fn root_tag_name(nome: &str, profile: &AbrasfProfile) -> String {
    if profile.namespace_qualificado {
        format!("nfse:{nome}")
    } else {
        nome.to_owned()
    }
}

/// Monta `<GerarNfseEnvio>` não assinado conforme o perfil ABRASF informado.
pub fn build_gerar_nfse_com_perfil(input: &EmitInput, profile: &AbrasfProfile) -> Result<String> {
    let rps = build_rps_declaracao(&input.emitente, &input.rps, profile)?;
    Ok(wrap_root("GerarNfseEnvio", vec![rps], profile))
}

/// Monta `<EnviarLoteRpsEnvio>` ou `<EnviarLoteRpsSincronoEnvio>` não assinado
/// conforme `input.modo_sincrono` e `profile`.
pub fn build_enviar_lote_rps(input: &LoteInput, profile: &AbrasfProfile) -> Result<String> {
    if input.rps.is_empty() {
        return Err(MunError::Validacao(
            "lote RPS deve conter ao menos um RPS".into(),
        ));
    }
    let mut rps_list = Vec::with_capacity(input.rps.len());
    for r in &input.rps {
        rps_list.push(build_rps_declaracao(&input.emitente, r, profile)?);
    }
    Ok(build_lote_envelope(input, rps_list, profile))
}

/// Monta o envelope do lote a partir de elementos `<Rps>` já prontos (assinados ou não).
pub(crate) fn build_lote_envelope(
    input: &LoteInput,
    rps_elements: Vec<String>,
    profile: &AbrasfProfile,
) -> String {
    let e = &input.emitente;
    let cnpj = digits(&e.cnpj);
    let mut lote_children = vec![tag(
        "NumeroLote",
        &[],
        TagContent::Text(&input.numero_lote.to_string()),
    )];
    if profile.versao.e_v1() {
        lote_children.push(tag("Cnpj", &[], TagContent::Text(&cnpj)));
    } else {
        lote_children.push(tag(
            "CpfCnpj",
            &[],
            TagContent::Children(vec![tag("Cnpj", &[], TagContent::Text(&cnpj))]),
        ));
    }
    if let Some(im) = &e.im {
        lote_children.push(tag("InscricaoMunicipal", &[], TagContent::Text(im)));
    }
    lote_children.push(tag(
        "QuantidadeRps",
        &[],
        TagContent::Text(&rps_elements.len().to_string()),
    ));
    lote_children.push(tag("ListaRps", &[], TagContent::Children(rps_elements)));

    let lote_id = format!("lote{}", input.numero_lote);
    let lote_rps = if profile.versao.e_v1() {
        tag(
            "LoteRps",
            &[("Id", &lote_id)],
            TagContent::Children(lote_children),
        )
    } else {
        tag(
            "LoteRps",
            &[("Id", &lote_id), ("versao", profile.versao.as_str())],
            TagContent::Children(lote_children),
        )
    };

    let root = if input.modo_sincrono {
        "EnviarLoteRpsSincronoEnvio"
    } else {
        "EnviarLoteRpsEnvio"
    };
    wrap_root(root, vec![lote_rps], profile)
}

/// Monta um único bloco `<Rps>...</Rps>` conforme a versão do perfil (`1.00` vs `2.x`).
pub(crate) fn build_rps_declaracao(
    e: &Emitente,
    r: &Rps,
    profile: &AbrasfProfile,
) -> Result<String> {
    if profile.versao.e_v1() {
        build_rps_v1(e, r, profile)
    } else {
        build_rps_v2(e, r, profile)
    }
}

/// ABRASF 1.00: `<Rps><InfRps Id="..."><IdentificacaoRps>...<NaturezaOperacao>...<Tomador>...`.
fn build_rps_v1(e: &Emitente, r: &Rps, profile: &AbrasfProfile) -> Result<String> {
    let s = &r.servico;
    let c_mun = s.c_mun_prestacao.clone().unwrap_or_else(|| e.c_mun.clone());
    let ident_rps = tag(
        "IdentificacaoRps",
        &[],
        TagContent::Children(vec![
            tag("Numero", &[], TagContent::Text(&r.numero.to_string())),
            tag("Serie", &[], TagContent::Text(&r.serie)),
            tag("Tipo", &[], TagContent::Text(&r.tipo.to_string())),
        ]),
    );

    let valores = build_valores_servico(r, profile)?;
    let mut servico = vec![valores];
    if !s.item_lista_servico.trim().is_empty() {
        servico.push(tag(
            "ItemListaServico",
            &[],
            TagContent::Text(&s.item_lista_servico),
        ));
    }
    if let Some(cnae) = &s.cnae {
        servico.push(tag("CodigoCnae", &[], TagContent::Text(cnae)));
    }
    if let Some(ct) = &s.cod_tributacao_municipio {
        servico.push(tag("CodigoTributacaoMunicipio", &[], TagContent::Text(ct)));
    }
    servico.push(tag(
        "Discriminacao",
        &[],
        TagContent::Text(&s.discriminacao),
    ));
    servico.push(tag("CodigoMunicipio", &[], TagContent::Text(&c_mun)));

    let mut prest = vec![tag("Cnpj", &[], TagContent::Text(&digits(&e.cnpj)))];
    if let Some(im) = &e.im {
        prest.push(tag("InscricaoMunicipal", &[], TagContent::Text(im)));
    }

    let mut inf = vec![
        ident_rps,
        tag(
            "DataEmissao",
            &[],
            TagContent::Text(&profile.formatar_data(&r.data_emissao)),
        ),
        tag(
            "NaturezaOperacao",
            &[],
            TagContent::Text(r.natureza_operacao.as_deref().unwrap_or("1")),
        ),
    ];
    if let Some(reg) = &r.regime_especial_tributacao {
        inf.push(tag("RegimeEspecialTributacao", &[], TagContent::Text(reg)));
    }
    inf.push(tag(
        "OptanteSimplesNacional",
        &[],
        TagContent::Text(if e.optante_simples { "1" } else { "2" }),
    ));
    inf.push(tag(
        "IncentivadorCultural",
        &[],
        TagContent::Text(if r.incentivador_cultural { "1" } else { "2" }),
    ));
    inf.push(tag("Status", &[], TagContent::Text("1")));
    inf.push(tag("Servico", &[], TagContent::Children(servico)));
    inf.push(tag("Prestador", &[], TagContent::Children(prest)));
    if let Some(t) = build_tomador(&r.tomador, profile) {
        inf.push(t);
    }
    if let Some(cc) = &s.construcao_civil {
        inf.push(build_construcao_civil(cc));
    }

    let id = format!("rps{}{}", r.numero, r.serie);
    let inf_rps = tag("InfRps", &[("Id", &id)], TagContent::Children(inf));
    Ok(tag("Rps", &[], TagContent::Children(vec![inf_rps])))
}

/// ABRASF 2.00..2.04: `<Rps><InfDeclaracaoPrestacaoServico Id="...">`.
fn build_rps_v2(e: &Emitente, r: &Rps, profile: &AbrasfProfile) -> Result<String> {
    let s = &r.servico;
    let cnae = s
        .cnae
        .as_deref()
        .ok_or_else(|| MunError::Validacao("ABRASF 2.x exige CodigoCnae".into()))?;
    let c_mun = s.c_mun_prestacao.clone().unwrap_or_else(|| e.c_mun.clone());

    let ident_rps = tag(
        "IdentificacaoRps",
        &[],
        TagContent::Children(vec![
            tag("Numero", &[], TagContent::Text(&r.numero.to_string())),
            tag("Serie", &[], TagContent::Text(&r.serie)),
            tag("Tipo", &[], TagContent::Text(&r.tipo.to_string())),
        ]),
    );
    let rps_block = tag(
        "Rps",
        &[],
        TagContent::Children(vec![
            ident_rps,
            tag(
                "DataEmissao",
                &[],
                TagContent::Text(&profile.formatar_data(&r.data_emissao)),
            ),
            tag("Status", &[], TagContent::Text("1")),
        ]),
    );

    let valores = build_valores_servico(r, profile)?;
    let mut servico = vec![valores];
    servico.push(tag(
        "IssRetido",
        &[],
        TagContent::Text(if s.iss_retido { "1" } else { "2" }),
    ));
    if let Some(resp) = s.responsavel_retencao {
        servico.push(tag(
            "ResponsavelRetencao",
            &[],
            TagContent::Text(&resp.to_string()),
        ));
    }
    if !s.item_lista_servico.trim().is_empty() {
        servico.push(tag(
            "ItemListaServico",
            &[],
            TagContent::Text(&s.item_lista_servico),
        ));
    }
    servico.push(tag("CodigoCnae", &[], TagContent::Text(cnae)));
    if let Some(ct) = &s.cod_tributacao_municipio {
        servico.push(tag("CodigoTributacaoMunicipio", &[], TagContent::Text(ct)));
    }
    if let Some(nbs) = &s.nbs {
        servico.push(tag("CodigoNbs", &[], TagContent::Text(nbs)));
    }
    servico.push(tag(
        "Discriminacao",
        &[],
        TagContent::Text(&s.discriminacao),
    ));
    servico.push(tag("CodigoMunicipio", &[], TagContent::Text(&c_mun)));
    let exig = s.exigibilidade_iss.unwrap_or(1);
    servico.push(tag(
        "ExigibilidadeISS",
        &[],
        TagContent::Text(&exig.to_string()),
    ));
    if let Some(mun_inc) = &s.municipio_incidencia {
        servico.push(tag("MunicipioIncidencia", &[], TagContent::Text(mun_inc)));
    }
    if let Some(proc) = &s.numero_processo {
        servico.push(tag("NumeroProcesso", &[], TagContent::Text(proc)));
    }
    let servico = tag("Servico", &[], TagContent::Children(servico));

    let prestador = build_identificacao_prestador(&e.cnpj, e.im.as_deref());
    let comp_src = r.competencia.as_deref().unwrap_or(&r.data_emissao);
    let competencia = profile.formatar_data(comp_src);

    let id = format!("rps{}{}", r.numero, r.serie);
    let mut inf = vec![
        rps_block,
        tag("Competencia", &[], TagContent::Text(&competencia)),
        servico,
        prestador,
    ];
    if let Some(t) = build_tomador(&r.tomador, profile) {
        inf.push(t);
    }
    if let Some(interm) = &r.intermediario {
        inf.push(build_intermediario(interm, &c_mun));
    }
    if let Some(cc) = &s.construcao_civil {
        inf.push(build_construcao_civil(cc));
    }
    if let Some(reg) = &r.regime_especial_tributacao {
        inf.push(tag("RegimeEspecialTributacao", &[], TagContent::Text(reg)));
    }
    inf.push(tag(
        "OptanteSimplesNacional",
        &[],
        TagContent::Text(if e.optante_simples { "1" } else { "2" }),
    ));
    inf.push(tag(
        "IncentivoFiscal",
        &[],
        TagContent::Text(if r.incentivador_cultural { "1" } else { "2" }),
    ));

    let inf_decl = tag(
        "InfDeclaracaoPrestacaoServico",
        &[("Id", &id)],
        TagContent::Children(inf),
    );
    Ok(tag("Rps", &[], TagContent::Children(vec![inf_decl])))
}

pub(crate) fn build_valores_servico(r: &Rps, profile: &AbrasfProfile) -> Result<String> {
    let s = &r.servico;
    let mut valores = vec![tag(
        "ValorServicos",
        &[],
        TagContent::Text(&centavos(s.valor_centavos)),
    )];
    if s.valor_deducoes_centavos > 0 {
        valores.push(tag(
            "ValorDeducoes",
            &[],
            TagContent::Text(&centavos(s.valor_deducoes_centavos)),
        ));
    }
    if s.valor_pis_centavos > 0 {
        valores.push(tag(
            "ValorPis",
            &[],
            TagContent::Text(&centavos(s.valor_pis_centavos)),
        ));
    }
    if s.valor_cofins_centavos > 0 {
        valores.push(tag(
            "ValorCofins",
            &[],
            TagContent::Text(&centavos(s.valor_cofins_centavos)),
        ));
    }
    if s.valor_inss_centavos > 0 {
        valores.push(tag(
            "ValorInss",
            &[],
            TagContent::Text(&centavos(s.valor_inss_centavos)),
        ));
    }
    if s.valor_ir_centavos > 0 {
        valores.push(tag(
            "ValorIr",
            &[],
            TagContent::Text(&centavos(s.valor_ir_centavos)),
        ));
    }
    if s.valor_csll_centavos > 0 {
        valores.push(tag(
            "ValorCsll",
            &[],
            TagContent::Text(&centavos(s.valor_csll_centavos)),
        ));
    }
    if s.outras_retencoes_centavos > 0 {
        valores.push(tag(
            "OutrasRetencoes",
            &[],
            TagContent::Text(&centavos(s.outras_retencoes_centavos)),
        ));
    }
    if profile.versao.e_v1() {
        valores.push(tag(
            "IssRetido",
            &[],
            TagContent::Text(if s.iss_retido { "1" } else { "2" }),
        ));
    }
    if let Some(a) = &s.aliquota_iss {
        let formatada = profile.formatar_aliquota(a)?;
        valores.push(tag("Aliquota", &[], TagContent::Text(&formatada)));
    }
    if s.desconto_incondicionado_centavos > 0 {
        valores.push(tag(
            "DescontoIncondicionado",
            &[],
            TagContent::Text(&centavos(s.desconto_incondicionado_centavos)),
        ));
    }
    if s.desconto_condicionado_centavos > 0 {
        valores.push(tag(
            "DescontoCondicionado",
            &[],
            TagContent::Text(&centavos(s.desconto_condicionado_centavos)),
        ));
    }
    Ok(tag("Valores", &[], TagContent::Children(valores)))
}

pub(crate) fn build_identificacao_prestador(cnpj: &str, im: Option<&str>) -> String {
    let mut prest = vec![tag(
        "CpfCnpj",
        &[],
        TagContent::Children(vec![tag("Cnpj", &[], TagContent::Text(&digits(cnpj)))]),
    )];
    if let Some(im) = im {
        prest.push(tag("InscricaoMunicipal", &[], TagContent::Text(im)));
    }
    tag("Prestador", &[], TagContent::Children(prest))
}

pub(crate) fn build_cpfcnpj(doc: &str) -> String {
    let d = digits(doc);
    let inner = if d.len() == 11 {
        tag("Cpf", &[], TagContent::Text(&d))
    } else {
        tag("Cnpj", &[], TagContent::Text(&d))
    };
    tag("CpfCnpj", &[], TagContent::Children(vec![inner]))
}

fn build_endereco(e: &Endereco) -> String {
    let mut c = vec![
        tag("Endereco", &[], TagContent::Text(&e.logradouro)),
        tag("Numero", &[], TagContent::Text(&e.numero)),
    ];
    if let Some(cpl) = &e.complemento {
        c.push(tag("Complemento", &[], TagContent::Text(cpl)));
    }
    c.push(tag("Bairro", &[], TagContent::Text(&e.bairro)));
    c.push(tag("CodigoMunicipio", &[], TagContent::Text(&e.c_mun)));
    c.push(tag("Uf", &[], TagContent::Text(&e.uf)));
    c.push(tag("Cep", &[], TagContent::Text(&digits(&e.cep))));
    tag("Endereco", &[], TagContent::Children(c))
}

fn build_tomador(t: &Tomador, profile: &AbrasfProfile) -> Option<String> {
    let doc = t.doc.as_ref()?;
    let mut ident = vec![build_cpfcnpj(doc)];
    if let Some(im) = &t.im {
        ident.push(tag("InscricaoMunicipal", &[], TagContent::Text(im)));
    }
    let mut c = vec![tag(
        "IdentificacaoTomador",
        &[],
        TagContent::Children(ident),
    )];
    if let Some(rs) = &t.razao_social {
        c.push(tag("RazaoSocial", &[], TagContent::Text(rs)));
    }
    if let Some(end) = &t.endereco {
        c.push(build_endereco(end));
    }
    if let Some(em) = &t.email {
        c.push(tag(
            "Contato",
            &[],
            TagContent::Children(vec![tag("Email", &[], TagContent::Text(em))]),
        ));
    }
    let wrapper = if profile.versao.e_v1() {
        "Tomador"
    } else if matches!(profile.versao, crate::abrasf::profile::VersaoAbrasf::V2_04) {
        "TomadorServico"
    } else {
        "Tomador"
    };
    Some(tag(wrapper, &[], TagContent::Children(c)))
}

fn build_intermediario(i: &Intermediario, c_mun_padrao: &str) -> String {
    let mut ident = vec![build_cpfcnpj(&i.doc)];
    if let Some(im) = &i.im {
        ident.push(tag("InscricaoMunicipal", &[], TagContent::Text(im)));
    }
    let mut c = vec![tag(
        "IdentificacaoIntermediario",
        &[],
        TagContent::Children(ident),
    )];
    c.push(tag(
        "RazaoSocial",
        &[],
        TagContent::Text(i.razao_social.as_deref().unwrap_or("")),
    ));
    c.push(tag(
        "CodigoMunicipio",
        &[],
        TagContent::Text(i.c_mun.as_deref().unwrap_or(c_mun_padrao)),
    ));
    tag("Intermediario", &[], TagContent::Children(c))
}

fn build_construcao_civil(cc: &ConstrucaoCivil) -> String {
    let mut c = Vec::new();
    if let Some(cod) = &cc.codigo_obra {
        c.push(tag("CodigoObra", &[], TagContent::Text(cod)));
    }
    if let Some(art) = &cc.art {
        c.push(tag("Art", &[], TagContent::Text(art)));
    }
    tag("ConstrucaoCivil", &[], TagContent::Children(c))
}
