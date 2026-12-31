//! Dialeto da EloTech sobre a ABRASF 2.03.
//!
//! O WSDL publicado pelo provedor (`nfse203.wsdl`) usa nomes da ABRASF, mas tem esquema próprio:
//! - todo pedido leva `IdentificacaoRequerente`, com CNPJ, inscrição municipal, senha e o
//!   indicador `Homologa`;
//! - os serviços vão em `ListaItensServico`, e o item da LC 116 e o CNAE ficam só dentro dela;
//! - não há `GerarNfse`: a emissão é sempre por lote;
//! - o cancelamento exige a `ChaveAcesso` da nota;
//! - a consulta de lote usa o número do lote, porque o envio não devolve protocolo;
//! - não há `Id` nem `Signature` no XML.
//!
//! # Assinatura pendente
//!
//! Este módulo **não assina** as mensagens. Há prefeitura que pede "padrão de assinatura OASIS",
//! o que indica WS-Security no cabeçalho SOAP, mas o provedor não publica quais partes assinar
//! nem com quais algoritmos. **Onde a prefeitura exigir essa assinatura, a emissão não funciona.**
//!
//! Transporte, leitura das respostas e modelo são os mesmos do restante do motor.

use fiscal_core::xml_utils::{TagContent, tag};

use crate::abrasf::profile::AbrasfProfile;
use crate::abrasf::xml_rps::{
    build_cpfcnpj, build_identificacao_prestador, build_valores_servico, centavos, digits,
    wrap_root,
};
use crate::error::{MunError, Result};
use crate::model::{
    Ambiente, CancelInput, ConstrucaoCivil, ConsultaFaixaInput, ConsultaPeriodoInput,
    ConsultaRpsInput, Emitente, Endereco, LoteInput, Rps, SubstituirInput, TipoConsultaPeriodo,
    Tomador,
};
use crate::provider::ProviderCtx;

/// Código do Brasil na tabela de países do Banco Central.
const PAIS_BRASIL: &str = "1058";

/// Quem faz o pedido: vai em `IdentificacaoRequerente`.
///
/// O `Debug` mascara a senha.
#[derive(Clone, Copy)]
pub struct Requerente<'a> {
    cnpj: &'a str,
    inscricao_municipal: &'a str,
    senha: &'a str,
    homologa: bool,
}

impl std::fmt::Debug for Requerente<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Requerente")
            .field("cnpj", &self.cnpj)
            .field("inscricao_municipal", &self.inscricao_municipal)
            .field("senha", &"***")
            .field("homologa", &self.homologa)
            .finish()
    }
}

impl<'a> Requerente<'a> {
    /// Lê CNPJ, inscrição municipal, senha e ambiente do contexto.
    ///
    /// # Errors
    ///
    /// [`MunError::CredenciaisAusentes`] sem a senha, e [`MunError::Validacao`] se faltar o CNPJ
    /// ou a inscrição municipal, ou se a senha não tiver de 6 a 30 caracteres.
    pub fn do_contexto(ctx: &'a ProviderCtx) -> Result<Self> {
        let senha = ctx
            .credenciais
            .as_ref()
            .and_then(|c| c.senha.as_deref())
            .filter(|s| !s.is_empty())
            .ok_or(MunError::CredenciaisAusentes(
                "a EloTech exige a senha do webservice em credenciais.senha",
            ))?;
        if !(6..=30).contains(&senha.chars().count()) {
            return Err(MunError::Validacao(
                "a senha do webservice da EloTech deve ter de 6 a 30 caracteres".into(),
            ));
        }
        Ok(Self {
            cnpj: obrigatorio(ctx.cnpj.as_deref(), "ctx.cnpj")?,
            inscricao_municipal: obrigatorio(
                ctx.inscricao_municipal.as_deref(),
                "ctx.inscricao_municipal",
            )?,
            senha,
            homologa: ctx.ambiente == Ambiente::Homologacao,
        })
    }

    fn xml(&self) -> String {
        tag(
            "IdentificacaoRequerente",
            &[],
            TagContent::Children(vec![
                cnpj_xml(self.cnpj),
                texto("InscricaoMunicipal", self.inscricao_municipal),
                texto("Senha", self.senha),
                texto("Homologa", if self.homologa { "true" } else { "false" }),
            ]),
        )
    }
}

fn obrigatorio<'a>(valor: Option<&'a str>, campo: &str) -> Result<&'a str> {
    valor
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| MunError::Validacao(format!("{campo} é obrigatório na EloTech")))
}

fn texto(nome: &str, valor: &str) -> String {
    tag(nome, &[], TagContent::Text(valor))
}

fn grupo(nome: &str, filhos: Vec<String>) -> String {
    tag(nome, &[], TagContent::Children(filhos))
}

fn cnpj_xml(cnpj: &str) -> String {
    grupo("CpfCnpj", vec![texto("Cnpj", &digits(cnpj))])
}

fn identificacao_rps(numero: i64, serie: &str, tipo: u8) -> Result<String> {
    if serie.len() > 5
        || !serie.bytes().all(|b| b.is_ascii_digit())
        || serie.bytes().all(|b| b == b'0')
    {
        return Err(MunError::Validacao(format!(
            "a EloTech só aceita série de RPS numérica, de 1 a 5 dígitos: {serie:?}"
        )));
    }
    Ok(grupo(
        "IdentificacaoRps",
        vec![
            texto("Numero", &numero.to_string()),
            texto("Serie", serie),
            texto("Tipo", &tipo.to_string()),
        ],
    ))
}

/// Monta `<EnviarLoteRpsEnvio>` ou `<EnviarLoteRpsSincronoEnvio>`.
///
/// Cada RPS vira um único item em `ListaItensServico`, com quantidade 1.
///
/// # Errors
///
/// [`MunError::Validacao`] se o lote estiver vazio ou se faltar um dado que o esquema exige.
pub fn build_enviar_lote(
    input: &LoteInput,
    requerente: &Requerente<'_>,
    profile: &AbrasfProfile,
) -> Result<String> {
    if input.rps.is_empty() {
        return Err(MunError::Validacao(
            "lote RPS deve conter ao menos um RPS".into(),
        ));
    }
    let rps = input
        .rps
        .iter()
        .map(|r| build_rps(&input.emitente, r, profile))
        .collect::<Result<Vec<_>>>()?;
    let mut filhos = vec![
        texto("NumeroLote", &input.numero_lote.to_string()),
        cnpj_xml(&input.emitente.cnpj),
    ];
    if let Some(im) = &input.emitente.im {
        filhos.push(texto("InscricaoMunicipal", im));
    }
    filhos.push(texto("QuantidadeRps", &rps.len().to_string()));
    filhos.push(grupo("ListaRps", rps));
    let lote = tag(
        "LoteRps",
        &[("versao", profile.versao.as_str())],
        TagContent::Children(filhos),
    );
    let raiz = if input.modo_sincrono {
        "EnviarLoteRpsSincronoEnvio"
    } else {
        "EnviarLoteRpsEnvio"
    };
    Ok(wrap_root(raiz, vec![requerente.xml(), lote], profile))
}

fn build_rps(e: &Emitente, r: &Rps, profile: &AbrasfProfile) -> Result<String> {
    if r.intermediario.is_some() {
        return Err(MunError::Validacao(
            "a EloTech exige o endereço do intermediário, que o modelo comum não tem; \
             RPS com intermediário não é suportado"
                .into(),
        ));
    }
    if e.optante_simples && r.regime_especial_tributacao.is_none() {
        return Err(MunError::Validacao(
            "a EloTech não tem OptanteSimplesNacional; informe regime_especial_tributacao com o \
             código que a prefeitura usa para o Simples Nacional"
                .into(),
        ));
    }
    let identificacao = grupo(
        "Rps",
        vec![
            identificacao_rps(r.numero, &r.serie, r.tipo)?,
            texto("DataEmissao", &profile.formatar_data(&r.data_emissao)),
            texto("Status", "1"),
        ],
    );
    let competencia = r.competencia.as_deref().unwrap_or(&r.data_emissao);
    let mut inf = vec![
        identificacao,
        texto("Competencia", &profile.formatar_data(competencia)),
        build_servico(e, r, profile)?,
        build_identificacao_prestador(&e.cnpj, e.im.as_deref()),
    ];
    if let Some(t) = build_tomador(&r.tomador)? {
        inf.push(t);
    }
    if let Some(cc) = &r.servico.construcao_civil {
        inf.push(build_construcao_civil(cc)?);
    }
    if let Some(regime) = &r.regime_especial_tributacao {
        inf.push(texto("RegimeEspecialTributacao", regime));
    }
    inf.push(texto(
        "IncentivoFiscal",
        if r.incentivador_cultural { "1" } else { "2" },
    ));
    Ok(grupo(
        "Rps",
        vec![grupo("InfDeclaracaoPrestacaoServico", inf)],
    ))
}

fn build_servico(e: &Emitente, r: &Rps, profile: &AbrasfProfile) -> Result<String> {
    let s = &r.servico;
    let c_mun = s.c_mun_prestacao.as_deref().unwrap_or(&e.c_mun);
    let incidencia = match s.municipio_incidencia.as_deref() {
        Some(m) => m,
        None if c_mun == e.c_mun => c_mun,
        None => {
            return Err(MunError::Validacao(
                "a EloTech exige municipio_incidencia; informe-o quando o serviço é prestado \
                 fora do município do emitente"
                    .into(),
            ));
        }
    };
    let mut filhos = vec![
        build_valores_servico(r, profile)?,
        texto("IssRetido", if s.iss_retido { "1" } else { "2" }),
    ];
    if let Some(resp) = s.responsavel_retencao {
        filhos.push(texto("ResponsavelRetencao", &resp.to_string()));
    }
    filhos.push(texto("Discriminacao", &s.discriminacao));
    if let Some(ct) = &s.cod_tributacao_municipio {
        filhos.push(texto("CodigoTributacaoMunicipio", ct));
    }
    if let Some(nbs) = &s.nbs {
        filhos.push(texto("CodigoNbs", nbs));
    }
    filhos.push(texto("CodigoMunicipio", c_mun));
    filhos.push(texto(
        "ExigibilidadeISS",
        &s.exigibilidade_iss.unwrap_or(1).to_string(),
    ));
    filhos.push(texto("MunicipioIncidencia", incidencia));
    if let Some(processo) = &s.numero_processo {
        filhos.push(texto("NumeroProcesso", processo));
    }
    filhos.push(grupo("ListaItensServico", vec![build_item(r)?]));
    Ok(grupo("Servico", filhos))
}

/// O modelo comum tem um serviço por RPS: ele vira um item tributável, de quantidade 1.
fn build_item(r: &Rps) -> Result<String> {
    let s = &r.servico;
    let cnae = obrigatorio(s.cnae.as_deref(), "servico.cnae")?;
    let item = obrigatorio(
        Some(s.item_lista_servico.as_str()),
        "servico.item_lista_servico",
    )?;
    let desconto = s.desconto_incondicionado_centavos;
    let liquido = s
        .valor_centavos
        .checked_sub(desconto)
        .filter(|v| *v >= 0)
        .ok_or_else(|| {
            MunError::Validacao("o desconto incondicionado é maior que o valor do serviço".into())
        })?;
    let mut filhos = vec![
        texto("ItemListaServico", item),
        texto("CodigoCnae", cnae),
        texto("Descricao", &s.discriminacao),
        texto("Tributavel", "1"),
        texto("Quantidade", "1"),
        texto("ValorUnitario", &centavos(s.valor_centavos)),
    ];
    if desconto > 0 {
        filhos.push(texto("ValorDesconto", &centavos(desconto)));
    }
    filhos.push(texto("ValorLiquido", &centavos(liquido)));
    Ok(grupo("ItemServico", filhos))
}

fn build_tomador(t: &Tomador) -> Result<Option<String>> {
    if t.doc.is_none() && t.razao_social.is_none() && t.endereco.is_none() {
        return Ok(None);
    }
    let endereco = t.endereco.as_ref().ok_or_else(|| {
        MunError::Validacao("a EloTech exige o endereço do tomador (tomador.endereco)".into())
    })?;
    let mut identificacao = Vec::new();
    if let Some(doc) = &t.doc {
        identificacao.push(build_cpfcnpj(doc));
    }
    if let Some(im) = &t.im {
        identificacao.push(texto("InscricaoMunicipal", im));
    }
    let mut filhos = Vec::new();
    if !identificacao.is_empty() {
        filhos.push(grupo("IdentificacaoTomador", identificacao));
    }
    if let Some(razao) = &t.razao_social {
        filhos.push(texto("RazaoSocial", razao));
    }
    filhos.push(build_endereco(endereco));
    if let Some(email) = &t.email {
        filhos.push(grupo("Contato", vec![texto("Email", email)]));
    }
    Ok(Some(grupo("Tomador", filhos)))
}

fn build_endereco(e: &Endereco) -> String {
    let mut filhos = vec![texto("Endereco", &e.logradouro), texto("Numero", &e.numero)];
    if let Some(complemento) = &e.complemento {
        filhos.push(texto("Complemento", complemento));
    }
    filhos.push(texto("Bairro", &e.bairro));
    filhos.push(texto("CodigoMunicipio", &e.c_mun));
    filhos.push(texto("Uf", &e.uf));
    filhos.push(texto("CodigoPais", PAIS_BRASIL));
    filhos.push(texto("Cep", &digits(&e.cep)));
    grupo("Endereco", filhos)
}

fn build_construcao_civil(cc: &ConstrucaoCivil) -> Result<String> {
    Ok(grupo(
        "ConstrucaoCivil",
        vec![
            texto(
                "CodigoObra",
                obrigatorio(cc.codigo_obra.as_deref(), "construcao_civil.codigo_obra")?,
            ),
            texto(
                "Art",
                obrigatorio(cc.art.as_deref(), "construcao_civil.art")?,
            ),
        ],
    ))
}

fn build_pedido(input: &CancelInput, req: &Requerente<'_>, c_mun: &str) -> Result<String> {
    let numero = digits(&input.numero_nfse);
    if numero.is_empty() {
        return Err(MunError::Validacao(
            "numero_nfse é obrigatório para cancelamento".into(),
        ));
    }
    let chave = input
        .codigo_verificacao
        .as_deref()
        .map(str::trim)
        .filter(|c| c.len() == 32 && c.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| {
            MunError::Validacao(
                "a EloTech cancela pela ChaveAcesso da NFS-e (32 caracteres hexadecimais, em \
                 InfNfse/ChaveAcesso); informe-a em codigo_verificacao"
                    .into(),
            )
        })?;
    let identificacao = grupo(
        "IdentificacaoNfse",
        vec![
            texto("Numero", &numero),
            cnpj_xml(req.cnpj),
            texto("InscricaoMunicipal", req.inscricao_municipal),
            texto("CodigoMunicipio", c_mun),
        ],
    );
    Ok(grupo(
        "Pedido",
        vec![grupo(
            "InfPedidoCancelamento",
            vec![
                identificacao,
                texto("ChaveAcesso", chave),
                texto(
                    "CodigoCancelamento",
                    input.codigo_motivo.as_deref().unwrap_or("1"),
                ),
            ],
        )],
    ))
}

/// Monta `<CancelarNfseEnvio>`.
///
/// A `ChaveAcesso` da nota vem em [`CancelInput::codigo_verificacao`].
///
/// # Errors
///
/// [`MunError::Validacao`] sem o número da nota ou sem uma `ChaveAcesso` válida.
pub fn build_cancelar(
    input: &CancelInput,
    requerente: &Requerente<'_>,
    c_mun: &str,
    profile: &AbrasfProfile,
) -> Result<String> {
    let pedido = build_pedido(input, requerente, c_mun)?;
    Ok(wrap_root(
        "CancelarNfseEnvio",
        vec![requerente.xml(), pedido],
        profile,
    ))
}

/// Monta `<SubstituirNfseEnvio>`: o pedido de cancelamento e o RPS que gera a nota nova.
///
/// # Errors
///
/// Os mesmos de [`build_cancelar`] e [`build_enviar_lote`].
pub fn build_substituir(
    input: &SubstituirInput,
    requerente: &Requerente<'_>,
    profile: &AbrasfProfile,
) -> Result<String> {
    let emitente = &input.rps_substituto.emitente;
    let substituicao = grupo(
        "SubstituicaoNfse",
        vec![
            build_pedido(&input.cancelamento, requerente, &emitente.c_mun)?,
            build_rps(emitente, &input.rps_substituto.rps, profile)?,
        ],
    );
    Ok(wrap_root(
        "SubstituirNfseEnvio",
        vec![requerente.xml(), substituicao],
        profile,
    ))
}

/// Monta `<ConsultarLoteRpsEnvio>` pelo número do lote.
///
/// # Errors
///
/// [`MunError::Validacao`] se `numero_lote` não tiver só dígitos.
pub fn build_consultar_lote(
    numero_lote: &str,
    requerente: &Requerente<'_>,
    profile: &AbrasfProfile,
) -> Result<String> {
    let numero = numero_lote.trim();
    if numero.is_empty() || !numero.bytes().all(|b| b.is_ascii_digit()) {
        return Err(MunError::Validacao(
            "a EloTech consulta o lote pelo número do lote, só com dígitos, e não por protocolo"
                .into(),
        ));
    }
    Ok(wrap_root(
        "ConsultarLoteRpsEnvio",
        vec![requerente.xml(), texto("NumeroLote", numero)],
        profile,
    ))
}

/// Monta `<ConsultarNfseRpsEnvio>`.
///
/// # Errors
///
/// [`MunError::Validacao`] se a série não for numérica.
pub fn build_consultar_por_rps(
    input: &ConsultaRpsInput,
    requerente: &Requerente<'_>,
    profile: &AbrasfProfile,
) -> Result<String> {
    Ok(wrap_root(
        "ConsultarNfseRpsEnvio",
        vec![
            identificacao_rps(input.numero, &input.serie, input.tipo)?,
            requerente.xml(),
        ],
        profile,
    ))
}

/// Monta `<ConsultarNfseFaixaEnvio>`.
pub fn build_consultar_por_faixa(
    input: &ConsultaFaixaInput,
    requerente: &Requerente<'_>,
    profile: &AbrasfProfile,
) -> String {
    let mut faixa = vec![texto(
        "NumeroNfseInicial",
        &input.numero_inicial.to_string(),
    )];
    if let Some(fim) = input.numero_final {
        faixa.push(texto("NumeroNfseFinal", &fim.to_string()));
    }
    wrap_root(
        "ConsultarNfseFaixaEnvio",
        vec![
            requerente.xml(),
            grupo("Faixa", faixa),
            texto("Pagina", &input.pagina.max(1).to_string()),
        ],
        profile,
    )
}

/// Monta `<ConsultarNfseServicoPrestadoEnvio>` ou `<ConsultarNfseServicoTomadoEnvio>`.
pub fn build_consultar_por_periodo(
    input: &ConsultaPeriodoInput,
    requerente: &Requerente<'_>,
    profile: &AbrasfProfile,
) -> String {
    let raiz = match input.tipo_servico {
        TipoConsultaPeriodo::Prestado => "ConsultarNfseServicoPrestadoEnvio",
        TipoConsultaPeriodo::Tomado => "ConsultarNfseServicoTomadoEnvio",
    };
    let periodo = grupo(
        "PeriodoEmissao",
        vec![
            texto("DataInicial", &profile.formatar_data(&input.data_inicial)),
            texto("DataFinal", &profile.formatar_data(&input.data_final)),
        ],
    );
    wrap_root(
        raiz,
        vec![
            requerente.xml(),
            periodo,
            texto("Pagina", &input.pagina.max(1).to_string()),
        ],
        profile,
    )
}

#[cfg(feature = "client")]
mod envio {
    use super::*;
    use crate::abrasf::{parser, transport};
    use crate::model::{ConsultaListaOutput, ConsultaLoteOutput, EmitOutput, LoteOutput, Status};

    async fn enviar(
        operacao: &str,
        xml: &str,
        ctx: &ProviderCtx,
        endpoint: &str,
        profile: &AbrasfProfile,
    ) -> Result<(u16, String)> {
        let envelope = transport::montar_envelope_soap(operacao, xml, profile)?;
        transport::post_soap(ctx, endpoint, operacao, &envelope, profile).await
    }

    /// Envia um lote de RPS, síncrono ou assíncrono.
    ///
    /// No modo assíncrono a resposta traz só o número do lote, que é o que
    /// [`executar_consultar_lote`] recebe.
    pub async fn executar_enviar_lote(
        input: &LoteInput,
        ctx: &ProviderCtx,
        endpoint: &str,
        profile: &AbrasfProfile,
    ) -> Result<LoteOutput> {
        let xml = build_enviar_lote(input, &Requerente::do_contexto(ctx)?, profile)?;
        let operacao = if input.modo_sincrono {
            "RecepcionarLoteRpsSincrono"
        } else {
            "RecepcionarLoteRps"
        };
        let (http, corpo) = enviar(operacao, &xml, ctx, endpoint, profile).await?;
        let mut saida = parser::parse_lote_output(http, &corpo, input.modo_sincrono);
        if !input.modo_sincrono
            && (200..300).contains(&http)
            && saida.mensagens.is_empty()
            && saida.notas.is_empty()
            && saida.numero_lote.is_some()
        {
            saida.status = Status::Processando;
        }
        Ok(saida)
    }

    /// Cancela uma NFS-e.
    pub async fn executar_cancelar(
        input: &CancelInput,
        ctx: &ProviderCtx,
        endpoint: &str,
        c_mun: &str,
        profile: &AbrasfProfile,
    ) -> Result<EmitOutput> {
        let xml = build_cancelar(input, &Requerente::do_contexto(ctx)?, c_mun, profile)?;
        let (http, corpo) = enviar("CancelarNfse", &xml, ctx, endpoint, profile).await?;
        Ok(parser::parse_cancelamento_output(
            http,
            &corpo,
            &input.numero_nfse,
        ))
    }

    /// Substitui uma NFS-e.
    pub async fn executar_substituir(
        input: &SubstituirInput,
        ctx: &ProviderCtx,
        endpoint: &str,
        profile: &AbrasfProfile,
    ) -> Result<EmitOutput> {
        let xml = build_substituir(input, &Requerente::do_contexto(ctx)?, profile)?;
        let (http, corpo) = enviar("SubstituirNfse", &xml, ctx, endpoint, profile).await?;
        Ok(parser::parse_substituicao_output(http, &corpo))
    }

    /// Consulta um lote pelo número do lote.
    pub async fn executar_consultar_lote(
        numero_lote: &str,
        ctx: &ProviderCtx,
        endpoint: &str,
        profile: &AbrasfProfile,
    ) -> Result<ConsultaLoteOutput> {
        let xml = build_consultar_lote(numero_lote, &Requerente::do_contexto(ctx)?, profile)?;
        let (_, corpo) = enviar("ConsultarLoteRps", &xml, ctx, endpoint, profile).await?;
        Ok(parser::parse_consulta_lote_output(&corpo))
    }

    /// Consulta uma NFS-e pelo RPS.
    pub async fn executar_consultar_por_rps(
        input: &ConsultaRpsInput,
        ctx: &ProviderCtx,
        endpoint: &str,
        profile: &AbrasfProfile,
    ) -> Result<EmitOutput> {
        let xml = build_consultar_por_rps(input, &Requerente::do_contexto(ctx)?, profile)?;
        let (http, corpo) = enviar("ConsultarNfsePorRps", &xml, ctx, endpoint, profile).await?;
        Ok(parser::parse_emit_output(http, &corpo))
    }

    /// Consulta NFS-e por faixa de números.
    pub async fn executar_consultar_por_faixa(
        input: &ConsultaFaixaInput,
        ctx: &ProviderCtx,
        endpoint: &str,
        profile: &AbrasfProfile,
    ) -> Result<ConsultaListaOutput> {
        let xml = build_consultar_por_faixa(input, &Requerente::do_contexto(ctx)?, profile);
        let (_, corpo) = enviar("ConsultarNfsePorFaixa", &xml, ctx, endpoint, profile).await?;
        Ok(parser::parse_lista_output(&corpo))
    }

    /// Consulta NFS-e de serviços prestados ou tomados por período de emissão.
    pub async fn executar_consultar_por_periodo(
        input: &ConsultaPeriodoInput,
        ctx: &ProviderCtx,
        endpoint: &str,
        profile: &AbrasfProfile,
    ) -> Result<ConsultaListaOutput> {
        let operacao = match input.tipo_servico {
            TipoConsultaPeriodo::Prestado => "ConsultarNfseServicoPrestado",
            TipoConsultaPeriodo::Tomado => "ConsultarNfseServicoTomado",
        };
        let xml = build_consultar_por_periodo(input, &Requerente::do_contexto(ctx)?, profile);
        let (_, corpo) = enviar(operacao, &xml, ctx, endpoint, profile).await?;
        Ok(parser::parse_lista_output(&corpo))
    }
}

#[cfg(feature = "client")]
pub use envio::{
    executar_cancelar, executar_consultar_lote, executar_consultar_por_faixa,
    executar_consultar_por_periodo, executar_consultar_por_rps, executar_enviar_lote,
    executar_substituir,
};
