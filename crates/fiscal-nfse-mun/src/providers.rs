//! Provedores municipais Tier 1 implementados sobre o motor ABRASF parametrizável,
//! São Paulo (PMSP próprio v1/v2) e Simpliss (DPS Nacional municipal + ABRASF 2.03).
//!
//! - **SAOPAULO** (PMSP v1/v2): São Paulo (`3550308`)
//! - **ISSNet** (ABRASF 2.04): Brasília (`5300108`), Goiânia (`5208707`), Macapá (`1600303`), Ribeirão Preto (`3543402`)
//! - **Giss** (ABRASF 2.04 + `aliquota_dividir_100 = true`): Maceió (`2704302`), Guarulhos (`3518800`), Santo André (`3547809`), Caraguatatuba (`3513801`)
//! - **DSF** (ABRASF 2.03 completo): Sorocaba (`3552205`), Belém (`1501402`), Campinas (`3509502`), Campo Grande (`5002704`), Teresina (`2211001`), João Pessoa (`2507507`)
//! - **WebISS** (ABRASF 2.02 + certificado/credenciais): Aracaju (`2800308`), Palmas (`1721000`)
//! - **Simpliss**: Santana de Parnaíba (`3547304`, DPS Nacional em `/v2/nfsen`) e Presidente Prudente (`3541406`, ABRASF 2.03)
//!
//! Os provedores ABRASF Tier 2 ficam em [`tier2`].

#![cfg(feature = "client")]

pub mod tier2;

use crate::abrasf::{self, AbrasfProfile};
use crate::capabilities::{AutenticacaoSuportada, ProviderCapabilities};
use crate::catalog::{DestinoNfse, resolve_municipio};
use crate::error::{MunError, Result};
use crate::model::{
    Ambiente, CancelInput, ConsultaFaixaInput, ConsultaListaOutput, ConsultaLoteOutput,
    ConsultaPeriodoInput, ConsultaRpsInput, EmitInput, EmitOutput, LinkParams, LoteInput,
    LoteOutput, MensagemRetorno, SituacaoLoteOutput, Status, SubstituirInput,
};
use crate::provider::{MunicipalProvider, ProviderCtx};

/// URLs de webservice de um provedor por ambiente.
#[derive(Debug, Clone, Copy)]
pub struct Endpoints {
    pub homologacao: &'static str,
    pub producao: &'static str,
}

/// Exige `ProviderCtx::endpoint_override` ao cancelar em `Ambiente::Homologacao`
/// para provedores cujo serviço de cancelamento compartilha o endereço de
/// produção sem marcação de ambiente (como `IPM` e `SAOPAULO`).
pub(crate) fn exigir_override_cancelamento_homologacao(
    provedor: &str,
    motivo: &str,
    ctx: &ProviderCtx,
) -> Result<()> {
    if ctx.ambiente == Ambiente::Homologacao
        && ctx
            .endpoint_override
            .as_deref()
            .map(str::trim)
            .is_none_or(str::is_empty)
    {
        return Err(MunError::Validacao(format!(
            "cancelamento {provedor} em homologação exige ProviderCtx::endpoint_override ({motivo})"
        )));
    }
    Ok(())
}

/// Exige `ctx.codigo_municipio` com 7 dígitos IBGE no cancelamento, evitando
/// que qualquer provedor assuma um município padrão no XML ou no roteamento.
pub(crate) fn exigir_ibge_cancelamento<'a>(
    provedor: &str,
    ctx: &'a ProviderCtx,
) -> Result<&'a str> {
    ctx.codigo_municipio
        .as_deref()
        .map(str::trim)
        .filter(|s| s.len() == 7 && s.bytes().all(|b| b.is_ascii_digit()))
        .ok_or_else(|| {
            MunError::Validacao(format!(
                "ctx.codigo_municipio (IBGE 7 dígitos) é obrigatório para cancelar NFS-e em {provedor}"
            ))
        })
}

/// Valida o destino no catálogo e resolve a URL efetiva de um provedor municipal
/// ou `NacionalMunicipal` antes de qualquer acesso à rede.
///
/// Regras:
/// - Município mapeado no catálogo para outro provedor ou `PadraoNacional` é
///   recusado com [`MunError::MunicipioNaoSuportado`], mesmo com `endpoint_override`.
/// - Município mapeado para `provedor` (`Municipal` ou `NacionalMunicipal`) usa
///   `endpoint_override` se informado ou a URL do catálogo para o ambiente; se a
///   URL do catálogo para o ambiente estiver vazia (ex.: EL em homologação),
///   devolve [`MunError::Validacao`] orientando informar `endpoint_override`.
/// - Município não mapeado sem `endpoint_override` devolve
///   [`MunError::MunicipioNaoSuportado`] (ou usa `gateway_compartilhado`, quando
///   fornecido por provedor de gateway único como o Ginfes).
/// - Sem `ibge` e sem `endpoint_override`, devolve [`MunError::Validacao`] (ou
///   usa `gateway_compartilhado` quando aplicável).
fn validar_e_resolver_endpoint_interno(
    provedor: &str,
    ibge: Option<&str>,
    ctx: &ProviderCtx,
    gateway_compartilhado: Option<Endpoints>,
) -> Result<String> {
    let override_url = ctx
        .endpoint_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let cod = ibge.map(str::trim).filter(|s| !s.is_empty());

    if let Some(c) = cod {
        match resolve_municipio(c) {
            Some(DestinoNfse::Municipal(b)) if b.provedor == provedor => {
                if let Some(ov) = override_url {
                    return Ok(ov.to_owned());
                }
                let url = match ctx.ambiente {
                    Ambiente::Producao => b.endpoint_producao,
                    Ambiente::Homologacao => b.endpoint_homologacao,
                };
                if url.trim().is_empty() {
                    return Err(MunError::Validacao(format!(
                        "{provedor} não possui URL pública configurada para este ambiente no município {c}; informe ProviderCtx::endpoint_override"
                    )));
                }
                return Ok(url);
            }
            Some(DestinoNfse::NacionalMunicipal(b)) if b.provedor == provedor => {
                if let Some(ov) = override_url {
                    return Ok(ov.to_owned());
                }
                let url = match ctx.ambiente {
                    Ambiente::Producao => b.endpoint_producao,
                    Ambiente::Homologacao => b.endpoint_homologacao,
                };
                if url.trim().is_empty() {
                    return Err(MunError::Validacao(format!(
                        "{provedor} não possui URL pública configurada para este ambiente no município {c}; informe ProviderCtx::endpoint_override"
                    )));
                }
                return Ok(url);
            }
            Some(_) => {
                return Err(MunError::MunicipioNaoSuportado(format!(
                    "município {c} está mapeado para outro provedor/destino, não para {provedor}"
                )));
            }
            None => {
                if let Some(ov) = override_url {
                    return Ok(ov.to_owned());
                }
                if let Some(gw) = gateway_compartilhado {
                    return Ok(match ctx.ambiente {
                        Ambiente::Producao => gw.producao.to_owned(),
                        Ambiente::Homologacao => gw.homologacao.to_owned(),
                    });
                }
                return Err(MunError::MunicipioNaoSuportado(format!(
                    "município {c} não está mapeado no catálogo para {provedor}; informe ProviderCtx::endpoint_override"
                )));
            }
        }
    }

    if let Some(ov) = override_url {
        return Ok(ov.to_owned());
    }
    if let Some(gw) = gateway_compartilhado {
        return Ok(match ctx.ambiente {
            Ambiente::Producao => gw.producao.to_owned(),
            Ambiente::Homologacao => gw.homologacao.to_owned(),
        });
    }
    Err(MunError::Validacao(format!(
        "ctx.codigo_municipio ou ProviderCtx::endpoint_override é obrigatório para {provedor}"
    )))
}

/// Valida município e resolve endpoint sem fallback para outro município.
pub(crate) fn validar_e_resolver_endpoint(
    provedor: &str,
    ibge: Option<&str>,
    ctx: &ProviderCtx,
) -> Result<String> {
    validar_e_resolver_endpoint_interno(provedor, ibge, ctx, None)
}

/// Valida município contra o catálogo (recusando cidades de outros provedores) e
/// resolve o endpoint de um gateway compartilhado (ex.: Ginfes).
pub(crate) fn validar_e_resolver_endpoint_gateway(
    provedor: &str,
    ibge: Option<&str>,
    ctx: &ProviderCtx,
    gateway: Endpoints,
) -> Result<String> {
    validar_e_resolver_endpoint_interno(provedor, ibge, ctx, Some(gateway))
}

/// Macro auxiliar para implementar os 9 métodos ABRASF completos sobre um `AbrasfProfile`.
macro_rules! impl_abrasf_provider {
    (
        $ty:ident,
        nome: $nome:expr,
        versao: $versao:expr,
        municipios: $municipios:expr,
        profile: $profile_fn:expr,
        capabilities: $caps_fn:expr
    ) => {
        #[async_trait::async_trait]
        impl MunicipalProvider for $ty {
            fn nome(&self) -> &'static str {
                $nome
            }
            fn versao(&self) -> &'static str {
                $versao
            }
            fn capabilities(&self) -> ProviderCapabilities {
                $caps_fn()
            }
            fn municipios(&self) -> &'static [&'static str] {
                $municipios
            }
            async fn emitir(&self, input: &EmitInput, ctx: &ProviderCtx) -> Result<EmitOutput> {
                let endpoint =
                    validar_e_resolver_endpoint($nome, Some(&input.emitente.c_mun), ctx)?;
                abrasf::executar_gerar_nfse(input, ctx, &endpoint, &$profile_fn()).await
            }
            async fn emitir_lote(
                &self,
                input: &LoteInput,
                ctx: &ProviderCtx,
            ) -> Result<LoteOutput> {
                let endpoint =
                    validar_e_resolver_endpoint($nome, Some(&input.emitente.c_mun), ctx)?;
                abrasf::executar_enviar_lote(input, ctx, &endpoint, &$profile_fn()).await
            }
            async fn cancelar(&self, input: &CancelInput, ctx: &ProviderCtx) -> Result<EmitOutput> {
                let ibge = exigir_ibge_cancelamento($nome, ctx)?;
                let endpoint = validar_e_resolver_endpoint($nome, Some(ibge), ctx)?;
                abrasf::executar_cancelar_nfse(input, ctx, &endpoint, ibge, &$profile_fn()).await
            }
            async fn substituir(
                &self,
                input: &SubstituirInput,
                ctx: &ProviderCtx,
            ) -> Result<EmitOutput> {
                let endpoint = validar_e_resolver_endpoint(
                    $nome,
                    Some(&input.rps_substituto.emitente.c_mun),
                    ctx,
                )?;
                abrasf::executar_substituir_nfse(input, ctx, &endpoint, &$profile_fn()).await
            }
            async fn consultar_lote(
                &self,
                protocolo: &str,
                ctx: &ProviderCtx,
            ) -> Result<ConsultaLoteOutput> {
                let endpoint =
                    validar_e_resolver_endpoint($nome, ctx.codigo_municipio.as_deref(), ctx)?;
                abrasf::executar_consultar_lote(protocolo, ctx, &endpoint, &$profile_fn()).await
            }
            async fn consultar_situacao_lote(
                &self,
                protocolo: &str,
                ctx: &ProviderCtx,
            ) -> Result<SituacaoLoteOutput> {
                let endpoint =
                    validar_e_resolver_endpoint($nome, ctx.codigo_municipio.as_deref(), ctx)?;
                abrasf::executar_consultar_situacao_lote(protocolo, ctx, &endpoint, &$profile_fn())
                    .await
            }
            async fn consultar_por_rps(
                &self,
                input: &ConsultaRpsInput,
                ctx: &ProviderCtx,
            ) -> Result<EmitOutput> {
                let endpoint =
                    validar_e_resolver_endpoint($nome, ctx.codigo_municipio.as_deref(), ctx)?;
                abrasf::executar_consultar_por_rps(input, ctx, &endpoint, &$profile_fn()).await
            }
            async fn consultar_por_faixa(
                &self,
                input: &ConsultaFaixaInput,
                ctx: &ProviderCtx,
            ) -> Result<ConsultaListaOutput> {
                let endpoint =
                    validar_e_resolver_endpoint($nome, ctx.codigo_municipio.as_deref(), ctx)?;
                abrasf::executar_consultar_por_faixa(input, ctx, &endpoint, &$profile_fn()).await
            }
            async fn consultar_por_periodo(
                &self,
                input: &ConsultaPeriodoInput,
                ctx: &ProviderCtx,
            ) -> Result<ConsultaListaOutput> {
                let endpoint =
                    validar_e_resolver_endpoint($nome, ctx.codigo_municipio.as_deref(), ctx)?;
                abrasf::executar_consultar_por_periodo(input, ctx, &endpoint, &$profile_fn()).await
            }
            fn gerar_link(&self, params: &LinkParams) -> Option<String> {
                $profile_fn().gerar_link(params)
            }
        }
    };
}

// ── 1. ISSNet (ABRASF 2.04) ─────────────────────────────────────────────────

/// **ISSNet** — ABRASF 2.04 (Brasília, Goiânia, Macapá, Ribeirão Preto).
pub struct IssNet;
pub static ISSNET: IssNet = IssNet;

impl IssNet {
    pub const ENDPOINTS: Endpoints = Endpoints {
        homologacao: "https://www.issnetonline.com.br/homologaabrasf/webservicenfse204/nfse.asmx",
        producao: "https://nfse.issnetonline.com.br/abrasf204/df/nfse.asmx",
    };

    /// Perfil ABRASF 2.04 do provedor ISSNet.
    pub const fn profile() -> AbrasfProfile {
        let mut p = AbrasfProfile::v2_04();
        p.link_template = Some(
            "https://nfse.issnetonline.com.br/online/NotaDigital/VerificaAutenticidade.aspx?cnpj={cnpj}&numero={numero}&codigo={codigo}",
        );
        p
    }

    pub const fn caps() -> ProviderCapabilities {
        let mut c = ProviderCapabilities::abrasf_completo();
        c.gerar_link = true;
        c
    }
}

impl_abrasf_provider!(
    IssNet,
    nome: "ISSNet",
    versao: "2.04",
    municipios: &["5300108", "5208707", "1600303", "3543402"],
    profile: IssNet::profile,
    capabilities: IssNet::caps
);

// ── 2. Giss (ABRASF 2.04 com quirk Dividir100) ──────────────────────────────

/// **Giss** — ABRASF 2.04 com `aliquota_dividir_100 = true` (Maceió, Guarulhos,
/// Santo André, Caraguatatuba).
pub struct Giss;
pub static GISS: Giss = Giss;

impl Giss {
    pub const ENDPOINTS: Endpoints = Endpoints {
        homologacao: "https://v2-ws-homologacao.giss.com.br/service-ws/nf/nfse-ws",
        producao: "https://ws-guarulhos.giss.com.br/service-ws/nf/nfse-ws",
    };

    /// Perfil ABRASF 2.04 do provedor Giss (alíquota dividida por 100).
    pub const fn profile() -> AbrasfProfile {
        let mut p = AbrasfProfile::v2_04();
        p.aliquota_dividir_100 = true;
        p.link_template = Some(
            "https://v2.giss.com.br/nfse/verificar?cnpj={cnpj}&numero={numero}&codigo={codigo}",
        );
        p
    }

    pub const fn caps() -> ProviderCapabilities {
        let mut c = ProviderCapabilities::abrasf_completo();
        c.gerar_link = true;
        c
    }
}

impl_abrasf_provider!(
    Giss,
    nome: "Giss",
    versao: "2.04",
    municipios: &["2704302", "3518800", "3547809", "3513801"],
    profile: Giss::profile,
    capabilities: Giss::caps
);

// ── 3. DSF completo (ABRASF 2.03) ───────────────────────────────────────────

/// **DSF** — ABRASF 2.03 completo (Sorocaba, Belém, Campinas, Campo Grande,
/// Teresina, João Pessoa).
pub struct Dsf;
pub static DSF: Dsf = Dsf;

impl Dsf {
    pub const ENDPOINTS: Endpoints = Endpoints {
        homologacao: "https://homolsod.dsfweb.com.br/notafiscal-abrasfv203-ws/NotaFiscalSoap",
        producao: "https://notafiscal.sorocaba.sp.gov.br/notafiscal-abrasfv203-ws/NotaFiscalSoap",
    };

    /// Perfil ABRASF 2.03 do provedor DSF.
    pub const fn profile() -> AbrasfProfile {
        AbrasfProfile::v2_03()
    }

    pub const fn caps() -> ProviderCapabilities {
        ProviderCapabilities::abrasf_completo()
    }
}

impl_abrasf_provider!(
    Dsf,
    nome: "DSF",
    versao: "2.03",
    municipios: &["3552205", "1501402", "3509502", "5002704", "2211001", "2507507"],
    profile: Dsf::profile,
    capabilities: Dsf::caps
);

// ── 4. WebISS (ABRASF 2.02) ─────────────────────────────────────────────────

/// **WebISS** — ABRASF 2.02 (Aracaju, Palmas e municípios configuráveis com
/// certificado e/ou credenciais).
pub struct WebIss;
pub static WEBISS: WebIss = WebIss;

impl WebIss {
    pub const ENDPOINTS: Endpoints = Endpoints {
        homologacao: "https://homologacao.webiss.com.br/ws/nfse.asmx",
        producao: "https://aracajuse.webiss.com.br/ws/nfse.asmx",
    };

    /// Perfil ABRASF 2.02 do provedor WebISS.
    pub const fn profile() -> AbrasfProfile {
        let mut p = AbrasfProfile::v2_02();
        p.link_template = Some(
            "https://www.webiss.com.br/nfse/verificar?cnpj={cnpj}&numero={numero}&codigo={codigo}",
        );
        p
    }

    pub const fn caps() -> ProviderCapabilities {
        let mut c = ProviderCapabilities::abrasf_completo();
        c.gerar_link = true;
        c.autenticacao = AutenticacaoSuportada {
            mtls: true,
            usuario_senha: true,
            token: false,
        };
        c
    }
}

impl_abrasf_provider!(
    WebIss,
    nome: "WebISS",
    versao: "2.02",
    municipios: &["2800308", "1721000"],
    profile: WebIss::profile,
    capabilities: WebIss::caps
);

// ── 5. São Paulo (PMSP próprio v1/v2) ───────────────────────────────────────

/// **São Paulo** (PMSP) — sistema próprio, RPS+lote, 2 assinaturas RSA (v1 e v2).
pub struct SaoPaulo;
pub static SAOPAULO: SaoPaulo = SaoPaulo;

impl SaoPaulo {
    /// WS novo (layout v1+v2 com IBS/CBS). O antigo só suporta v1.
    pub const WS: &'static str = "https://nfews.prefeitura.sp.gov.br/lotenfe.asmx";
}

#[async_trait::async_trait]
impl MunicipalProvider for SaoPaulo {
    fn nome(&self) -> &'static str {
        "SAOPAULO"
    }
    fn versao(&self) -> &'static str {
        "v1/v2"
    }
    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            emitir_unitario: true,
            emitir_lote_sincrono: false,
            emitir_lote_assincrono: false,
            cancelar: true,
            substituir: false,
            consultar_por_numero: true,
            consultar_lote: true,
            consultar_situacao_lote: false,
            consultar_por_rps: true,
            consultar_por_faixa: false,
            consultar_por_periodo: false,
            gerar_link: true,
            consultar_link: false,
            autenticacao: AutenticacaoSuportada {
                mtls: true,
                usuario_senha: false,
                token: false,
            },
        }
    }
    fn municipios(&self) -> &'static [&'static str] {
        &["3550308"]
    }
    async fn emitir(&self, input: &EmitInput, ctx: &ProviderCtx) -> Result<EmitOutput> {
        let endpoint = validar_e_resolver_endpoint("SAOPAULO", Some(&input.emitente.c_mun), ctx)?;
        crate::saopaulo::emit(input, ctx, &endpoint).await
    }
    async fn cancelar(&self, input: &CancelInput, ctx: &ProviderCtx) -> Result<EmitOutput> {
        exigir_override_cancelamento_homologacao(
            "SAOPAULO",
            "CancelamentoNFe não distingue homologação de produção no mesmo endereço",
            ctx,
        )?;
        let ibge = exigir_ibge_cancelamento("SAOPAULO", ctx)?;
        let endpoint = validar_e_resolver_endpoint("SAOPAULO", Some(ibge), ctx)?;
        crate::saopaulo::cancelar(input, ctx, &endpoint).await
    }
    async fn consultar(&self, numero_nfse: &str, ctx: &ProviderCtx) -> Result<EmitOutput> {
        let endpoint =
            validar_e_resolver_endpoint("SAOPAULO", ctx.codigo_municipio.as_deref(), ctx)?;
        // numero_nfse no formato "numero|codigoVerificacao".
        let (num, cod) = numero_nfse.split_once('|').unwrap_or((numero_nfse, ""));
        crate::saopaulo::consultar(num, cod, ctx, &endpoint).await
    }
    async fn consultar_lote(
        &self,
        protocolo: &str,
        ctx: &ProviderCtx,
    ) -> Result<ConsultaLoteOutput> {
        let endpoint =
            validar_e_resolver_endpoint("SAOPAULO", ctx.codigo_municipio.as_deref(), ctx)?;
        crate::saopaulo::consultar_lote(protocolo, ctx, &endpoint).await
    }
    async fn consultar_por_rps(
        &self,
        input: &ConsultaRpsInput,
        ctx: &ProviderCtx,
    ) -> Result<EmitOutput> {
        let endpoint =
            validar_e_resolver_endpoint("SAOPAULO", ctx.codigo_municipio.as_deref(), ctx)?;
        crate::saopaulo::consultar_por_rps(input, ctx, &endpoint).await
    }
    fn gerar_link(&self, params: &LinkParams) -> Option<String> {
        crate::saopaulo::gerar_link(params)
    }
}

// ── 6. Simpliss (DPS Nacional em endpoint municipal + ABRASF 2.03) ──────────

/// **Simpliss** — suporta ambos os modos da plataforma:
/// - **DPS Nacional em endpoint municipal próprio** (ex.: Santana de Parnaíba `3547304`,
///   REST `/v2/nfsen` reutilizando `fiscal-nfse::nfse_102` + `sign_dps_xml` + GZip/Base64);
/// - **ABRASF 2.03** (ex.: Presidente Prudente `3541406`).
pub struct Simpliss;
pub static SIMPLISS: Simpliss = Simpliss;

impl Simpliss {
    /// Endpoints REST do modo DPS Nacional em Santana de Parnaíba (`/v2/nfsen`).
    pub const ENDPOINTS: Endpoints = Endpoints {
        homologacao: "https://homologacaoabrasf.simplissweb.com.br/v2/nfsen",
        producao: "https://santanadeparnaiba.simplissweb.com.br/v2/nfsen",
    };

    /// Endpoints SOAP do modo ABRASF 2.03.
    pub const ENDPOINTS_ABRASF: Endpoints = Endpoints {
        homologacao: "https://wshomologacao.simplissweb.com.br/nfseservice.svc",
        producao: "https://ws-presidenteprudente.simplissweb.com.br/nfseservice.svc",
    };

    /// Perfil ABRASF 2.03 para municípios SimplISS nesse padrão.
    pub const fn profile_abrasf() -> AbrasfProfile {
        let mut p = AbrasfProfile::v2_03();
        p.soap_style = abrasf::SoapStyle::CabecDadosEscapado;
        p.namespace_qualificado = false;
        p.soap_action_template = "http://www.sistema.com.br/Sistema.Ws.Nfse/INfseService/{op}";
        p
    }

    fn usa_modo_nacional(ibge: Option<&str>) -> bool {
        matches!(
            ibge.and_then(resolve_municipio),
            Some(DestinoNfse::NacionalMunicipal(_))
        )
    }
}

/// Converte [`EmitInput`] para [`fiscal_nfse::nfse_102::DpsBuildData`] (sem ponto flutuante).
fn emit_input_para_dps_102(
    input: &EmitInput,
    ambiente: Ambiente,
) -> Result<fiscal_nfse::nfse_102::DpsBuildData> {
    use fiscal_nfse::nfse_102::{
        Documento, DpsBuildData, Endereco as End102, EnderecoNacional, IdeDps, Pessoa, Prestador,
        RegTrib, Servico as Serv102, TribMun, Tributacao, Valores,
    };

    let e = &input.emitente;
    let r = &input.rps;
    let s = &r.servico;

    let digits = |v: &str| -> String { v.chars().filter(|c| c.is_ascii_digit()).collect() };
    let centavos = |v: i64| -> String { format!("{}.{:02}", v / 100, (v % 100).abs()) };

    let dh_str = if r.data_emissao.contains('T') {
        r.data_emissao.clone()
    } else {
        format!("{}T00:00:00-03:00", r.data_emissao)
    };
    let dh_emi: fiscal_core::FiscalDateTime = dh_str
        .parse()
        .map_err(|err| MunError::Validacao(format!("data_emissao inválida para DPS: {err}")))?;
    let d_compet = r
        .competencia
        .as_deref()
        .unwrap_or(&r.data_emissao)
        .split('T')
        .next()
        .unwrap_or("")
        .to_owned();

    let n_dps = u64::try_from(r.numero)
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| MunError::Validacao("numero do RPS deve ser positivo".into()))?;

    let c_trib_nac = {
        let d = digits(&s.item_lista_servico);
        if d.len() == 6 { d } else { format!("{d:0>6}") }
    };

    let toma = r.tomador.doc.as_deref().map(|doc_raw| {
        let d = digits(doc_raw);
        let doc = if d.len() == 11 {
            Documento::Cpf(d)
        } else {
            Documento::Cnpj(d)
        };
        let end = r.tomador.endereco.as_ref().map(|en| End102 {
            nacional: Some(EnderecoNacional {
                c_mun: en.c_mun.clone(),
                cep: digits(&en.cep),
            }),
            exterior: None,
            x_lgr: en.logradouro.clone(),
            nro: en.numero.clone(),
            x_cpl: en.complemento.clone(),
            x_bairro: en.bairro.clone(),
        });
        Pessoa {
            doc,
            x_nome: r.tomador.razao_social.clone(),
            end,
            fone: None,
            email: r.tomador.email.clone(),
        }
    });

    let c_loc_prest = s.c_mun_prestacao.clone().unwrap_or_else(|| e.c_mun.clone());

    Ok(DpsBuildData {
        ide: IdeDps {
            tp_amb: match ambiente {
                Ambiente::Producao => "1".into(),
                Ambiente::Homologacao => "2".into(),
            },
            dh_emi,
            ver_aplic: "fiscalbr-1.02".into(),
            serie: r.serie.clone(),
            n_dps,
            d_compet,
            tp_emit: "1".into(),
            fin_nfse: "0".into(),
            c_loc_emi: e.c_mun.clone(),
            c_motivo_emis_ti: None,
        },
        prest: Prestador {
            doc: Documento::Cnpj(digits(&e.cnpj)),
            im: e.im.clone(),
            x_nome: Some(e.razao_social.clone()),
            end: None,
            fone: None,
            email: None,
            reg_trib: RegTrib {
                op_simp_nac: if e.optante_simples {
                    "3".into()
                } else {
                    "1".into()
                },
                reg_ap_trib_sn: if e.optante_simples {
                    Some("1".into())
                } else {
                    None
                },
                reg_esp_trib: r
                    .regime_especial_tributacao
                    .clone()
                    .unwrap_or_else(|| "0".into()),
            },
        },
        toma,
        ind_dest: "0".into(),
        dest: None,
        interm: None,
        serv: Serv102 {
            c_loc_prestacao: Some(c_loc_prest),
            c_pais_prestacao: None,
            c_trib_nac,
            c_trib_mun: s.cod_tributacao_municipio.clone(),
            c_nbs: s.nbs.clone(),
            c_int_contrib: None,
            x_desc_serv: s.discriminacao.clone(),
            ..Default::default()
        },
        valores: Valores {
            v_serv: centavos(s.valor_centavos),
            trib: Some(Tributacao {
                trib_mun: TribMun {
                    trib_issqn: "1".into(),
                    tp_ret_issqn: if s.iss_retido { "2".into() } else { "1".into() },
                    p_aliq: s.aliquota_iss.clone(),
                    ..Default::default()
                },
                trib_fed: None,
                ind_tot_trib: "0".into(),
                tot_trib: None,
            }),
            ..Default::default()
        },
        ibscbs: None,
    })
}

async fn simpliss_emitir_nacional(
    input: &EmitInput,
    ctx: &ProviderCtx,
    endpoint: &str,
) -> Result<EmitOutput> {
    let cert = fiscal_crypto::certificate::load_certificate(&ctx.pfx_der, &ctx.senha)
        .map_err(|e| MunError::Assinatura(format!("certificado: {e}")))?;
    let dps_data = emit_input_para_dps_102(input, ctx.ambiente)?;
    let dps_xml = fiscal_nfse::nfse_102::build_dps_xml(&dps_data)
        .map_err(|e| MunError::Validacao(format!("DPS 1.02: {e}")))?;
    let dps_assinada =
        fiscal_crypto::certificate::sign_dps_xml(&dps_xml, &cert.private_key, &cert.certificate)
            .map_err(|e| MunError::Assinatura(format!("assinatura DPS: {e}")))?;

    let payload = serde_json::json!({
        "dpsXmlGZipB64": fiscal_nfse::national_client::compactar(&dps_assinada)
    });
    let url = ctx.resolver_endpoint(endpoint);
    let http = ctx.http_client()?;
    let resp = http
        .post(url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .body(payload.to_string())
        .send()
        .await
        .map_err(|e| MunError::Transporte(format!("Simpliss REST: {e}")))?;
    let status = resp.status().as_u16();
    let body = resp
        .text()
        .await
        .map_err(|e| MunError::Transporte(format!("Simpliss leitura resposta: {e}")))?;

    parse_simpliss_nacional_retorno(status, &body)
}

fn parse_simpliss_nacional_retorno(status: u16, body: &str) -> Result<EmitOutput> {
    let json: serde_json::Value = serde_json::from_str(body).unwrap_or(serde_json::Value::Null);
    if !(200..300).contains(&status) {
        let mensagens = extrair_erros_json(&json);
        let motivo = if mensagens.is_empty() {
            Some(body.chars().take(500).collect())
        } else {
            abrasf::formatar_mensagens(&mensagens)
        };
        return Ok(EmitOutput {
            status: Status::Rejeitado,
            numero_nfse: None,
            codigo_verificacao: None,
            protocolo: None,
            data_emissao: None,
            xml: None,
            motivo,
            link: None,
            raw: body.to_owned(),
        });
    }

    let chave = json
        .get("chaveAcesso")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    let xml = json
        .get("nfseXmlGZipB64")
        .and_then(serde_json::Value::as_str)
        .and_then(|b64| fiscal_nfse::national_client::descompactar(b64, 16 * 1024 * 1024).ok());

    let parsed = xml
        .as_deref()
        .and_then(|x| fiscal_nfse::parser::parse_nfse_xml(x).ok());
    let numero_nfse = parsed
        .as_ref()
        .map(|n| n.numero.clone())
        .filter(|n| !n.is_empty())
        .or_else(|| chave.clone());
    let data_emissao = parsed.as_ref().and_then(|n| n.dh_proc.clone());

    if numero_nfse.is_some() || xml.is_some() {
        Ok(EmitOutput {
            status: Status::Autorizado,
            numero_nfse,
            codigo_verificacao: chave,
            protocolo: None,
            data_emissao,
            xml,
            motivo: None,
            link: None,
            raw: body.to_owned(),
        })
    } else {
        let mensagens = extrair_erros_json(&json);
        Ok(EmitOutput {
            status: Status::Rejeitado,
            numero_nfse: None,
            codigo_verificacao: None,
            protocolo: None,
            data_emissao: None,
            xml: None,
            motivo: abrasf::formatar_mensagens(&mensagens)
                .or_else(|| Some("resposta sem chave ou XML de NFS-e".into())),
            link: None,
            raw: body.to_owned(),
        })
    }
}

fn extrair_erros_json(json: &serde_json::Value) -> Vec<MensagemRetorno> {
    let mut out = Vec::new();
    for chave in ["erros", "Erros", "erro", "Erro"] {
        match json.get(chave) {
            Some(serde_json::Value::Array(arr)) => {
                for item in arr {
                    if let Some(m) = ler_msg_json(item) {
                        out.push(m);
                    }
                }
            }
            Some(obj @ serde_json::Value::Object(_)) => {
                if let Some(m) = ler_msg_json(obj) {
                    out.push(m);
                }
            }
            _ => {}
        }
    }
    out
}

fn ler_msg_json(v: &serde_json::Value) -> Option<MensagemRetorno> {
    let codigo = v
        .get("codigo")
        .or_else(|| v.get("Codigo"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_owned();
    let mensagem = v
        .get("descricao")
        .or_else(|| v.get("Descricao"))
        .or_else(|| v.get("mensagem"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_owned();
    let correcao = v
        .get("complemento")
        .or_else(|| v.get("Complemento"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    if codigo.is_empty() && mensagem.is_empty() {
        None
    } else {
        Some(MensagemRetorno {
            codigo,
            mensagem,
            correcao,
        })
    }
}

#[async_trait::async_trait]
impl MunicipalProvider for Simpliss {
    fn nome(&self) -> &'static str {
        "Simpliss"
    }
    fn versao(&self) -> &'static str {
        "1.02/2.03"
    }
    fn capabilities(&self) -> ProviderCapabilities {
        let mut c = ProviderCapabilities::abrasf_completo();
        c.consultar_por_numero = true;
        c
    }
    fn municipios(&self) -> &'static [&'static str] {
        &["3547304", "3541406"]
    }
    async fn emitir(&self, input: &EmitInput, ctx: &ProviderCtx) -> Result<EmitOutput> {
        let endpoint = validar_e_resolver_endpoint("Simpliss", Some(&input.emitente.c_mun), ctx)?;
        if Self::usa_modo_nacional(Some(&input.emitente.c_mun)) {
            simpliss_emitir_nacional(input, ctx, &endpoint).await
        } else {
            abrasf::executar_gerar_nfse(input, ctx, &endpoint, &Self::profile_abrasf()).await
        }
    }
    async fn emitir_lote(&self, input: &LoteInput, ctx: &ProviderCtx) -> Result<LoteOutput> {
        let endpoint = validar_e_resolver_endpoint("Simpliss", Some(&input.emitente.c_mun), ctx)?;
        abrasf::executar_enviar_lote(input, ctx, &endpoint, &Self::profile_abrasf()).await
    }
    async fn consultar(&self, chave_ou_numero: &str, ctx: &ProviderCtx) -> Result<EmitOutput> {
        let endpoint =
            validar_e_resolver_endpoint("Simpliss", ctx.codigo_municipio.as_deref(), ctx)?;
        let base = endpoint.trim_end_matches('/');
        let url = format!("{base}/{chave_ou_numero}");
        let http = ctx.http_client()?;
        let resp = http
            .get(&url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| MunError::Transporte(format!("Simpliss consulta: {e}")))?;
        let status = resp.status().as_u16();
        let body = resp
            .text()
            .await
            .map_err(|e| MunError::Transporte(format!("Simpliss leitura resposta: {e}")))?;
        parse_simpliss_nacional_retorno(status, &body)
    }
    async fn cancelar(&self, input: &CancelInput, ctx: &ProviderCtx) -> Result<EmitOutput> {
        let ibge = exigir_ibge_cancelamento("Simpliss", ctx)?;
        let endpoint = validar_e_resolver_endpoint("Simpliss", Some(ibge), ctx)?;
        abrasf::executar_cancelar_nfse(input, ctx, &endpoint, ibge, &Self::profile_abrasf()).await
    }
    async fn substituir(&self, input: &SubstituirInput, ctx: &ProviderCtx) -> Result<EmitOutput> {
        let endpoint = validar_e_resolver_endpoint(
            "Simpliss",
            Some(&input.rps_substituto.emitente.c_mun),
            ctx,
        )?;
        abrasf::executar_substituir_nfse(input, ctx, &endpoint, &Self::profile_abrasf()).await
    }
    async fn consultar_lote(
        &self,
        protocolo: &str,
        ctx: &ProviderCtx,
    ) -> Result<ConsultaLoteOutput> {
        let endpoint =
            validar_e_resolver_endpoint("Simpliss", ctx.codigo_municipio.as_deref(), ctx)?;
        abrasf::executar_consultar_lote(protocolo, ctx, &endpoint, &Self::profile_abrasf()).await
    }
    async fn consultar_situacao_lote(
        &self,
        protocolo: &str,
        ctx: &ProviderCtx,
    ) -> Result<SituacaoLoteOutput> {
        let endpoint =
            validar_e_resolver_endpoint("Simpliss", ctx.codigo_municipio.as_deref(), ctx)?;
        abrasf::executar_consultar_situacao_lote(protocolo, ctx, &endpoint, &Self::profile_abrasf())
            .await
    }
    async fn consultar_por_rps(
        &self,
        input: &ConsultaRpsInput,
        ctx: &ProviderCtx,
    ) -> Result<EmitOutput> {
        let endpoint =
            validar_e_resolver_endpoint("Simpliss", ctx.codigo_municipio.as_deref(), ctx)?;
        abrasf::executar_consultar_por_rps(input, ctx, &endpoint, &Self::profile_abrasf()).await
    }
    async fn consultar_por_faixa(
        &self,
        input: &ConsultaFaixaInput,
        ctx: &ProviderCtx,
    ) -> Result<ConsultaListaOutput> {
        let endpoint =
            validar_e_resolver_endpoint("Simpliss", ctx.codigo_municipio.as_deref(), ctx)?;
        abrasf::executar_consultar_por_faixa(input, ctx, &endpoint, &Self::profile_abrasf()).await
    }
    async fn consultar_por_periodo(
        &self,
        input: &ConsultaPeriodoInput,
        ctx: &ProviderCtx,
    ) -> Result<ConsultaListaOutput> {
        let endpoint =
            validar_e_resolver_endpoint("Simpliss", ctx.codigo_municipio.as_deref(), ctx)?;
        abrasf::executar_consultar_por_periodo(input, ctx, &endpoint, &Self::profile_abrasf()).await
    }
}

// ── Provedores Tier 3 (módulos dedicados) ───────────────────────────────────

pub mod el;
pub mod ginfes;
pub mod ipm;
pub mod salvador;

pub use el::{EL, El};
pub use ginfes::{GINFES, Ginfes};
pub use ipm::{IPM, Ipm};
pub use salvador::{ISS_SALVADOR, IssSalvador};

// ── Compatibilidade legada (não registrados como padrão em `registry::ALL`) ─

/// Provedor legado **SigISS** (mantido por retrocompatibilidade; Caraguatatuba migrou para [`Giss`]).
pub struct SigIss;
pub static SIGISS: SigIss = SigIss;
impl SigIss {
    pub const ENDPOINTS: Endpoints = Endpoints {
        homologacao: "https://testecaraguatatuba.meumunicipio.online/abrasf/ws/nfs",
        producao: "https://caraguatatuba.meumunicipio.online/abrasf/ws/nfs",
    };
}
#[async_trait::async_trait]
impl MunicipalProvider for SigIss {
    fn nome(&self) -> &'static str {
        "SigISS"
    }
    fn versao(&self) -> &'static str {
        "2.04"
    }
    fn municipios(&self) -> &'static [&'static str] {
        &[]
    }
    async fn emitir(&self, input: &EmitInput, ctx: &ProviderCtx) -> Result<EmitOutput> {
        let endpoint = match ctx.ambiente {
            Ambiente::Producao => Self::ENDPOINTS.producao,
            Ambiente::Homologacao => Self::ENDPOINTS.homologacao,
        };
        abrasf::emit(input, ctx, endpoint, "nfs#GerarNfse").await
    }
}
