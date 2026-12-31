//! Provedores ABRASF Tier 2: Fiorilli, Betha, Pronim, EloTech, Tributus e Sintese.
//!
//! Cada provedor é um [`ProvedorTier2`]: um perfil do motor ABRASF, as operações disponíveis e os
//! endpoints conhecidos. O que o provedor não oferece devolve [`MunError::NaoImplementado`].
//!
//! | Provedor | ABRASF | Autenticação | Endpoint |
//! |----------|--------|--------------|----------|
//! | Fiorilli | 2.01 | usuário e senha no corpo SOAP | um por município; homologação única |
//! | Betha | 2.02 | certificado (assinatura) | único em produção |
//! | Pronim | 2.03 ou 2.02 | certificado (assinatura) | um por município |
//! | EloTech | 2.03, com esquema próprio | senha no XML | um por município |
//! | Tributus | 2.04, **não confirmado** | **não confirmada** | não publicado |
//! | Sintese | 2.04, **não confirmado** | **não confirmada** | não publicado |
//!
//! Para município fora do catálogo, pegue o provedor por
//! [`crate::registry::resolve_por_nome`] e informe `endpoint_override` e `codigo_municipio` no
//! [`ProviderCtx`]. Sem endpoint conhecido a chamada falha antes do envio: nunca se usa o
//! endereço de outra cidade.
//!
//! Várias prefeituras desligaram o webservice ABRASF em 2026, ao migrar para o Padrão Nacional.
//! Confira a situação do município antes de integrar.

use crate::abrasf::{self, AbrasfProfile, NomesOperacao, SoapStyle, elotech};
use crate::capabilities::{AutenticacaoSuportada, ProviderCapabilities};
use crate::catalog::{DestinoNfse, resolve_municipio};
use crate::error::{MunError, Result};
use crate::model::{
    Ambiente, CancelInput, ConsultaFaixaInput, ConsultaListaOutput, ConsultaLoteOutput,
    ConsultaPeriodoInput, ConsultaRpsInput, EmitInput, EmitOutput, LoteInput, LoteOutput, Rps,
    SituacaoLoteOutput, SubstituirInput,
};
use crate::provider::{MunicipalProvider, ProviderCtx};

/// Quem monta o XML do provedor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dialeto {
    /// XML ABRASF do motor, conforme o perfil.
    Abrasf,
    /// Esquema próprio da EloTech ([`crate::abrasf::elotech`]).
    Elotech,
}

/// Provedor Tier 2 descrito por dados, sem código próprio por provedor.
#[derive(Debug)]
pub struct ProvedorTier2 {
    nome: &'static str,
    perfil: AbrasfProfile,
    dialeto: Dialeto,
    operacoes: ProviderCapabilities,
    municipios: &'static [&'static str],
    /// Endpoint de produção que vale para todos os municípios do provedor.
    producao: Option<&'static str>,
    /// Endpoint de homologação que vale para todos os municípios do provedor.
    homologacao: Option<&'static str>,
    /// O que dizer quando falta endpoint no ambiente pedido.
    sem_endpoint: &'static str,
    /// Máximo de RPS por lote, quando o provedor publica um.
    max_rps_lote: Option<usize>,
    /// `true` quando o esquema não tem `CodigoNbs` nem o município do intermediário.
    esquema_reduzido: bool,
}

const INFORME_ENDPOINT: &str = "informe o endereço do webservice em endpoint_override";

/// Operações de um provedor ABRASF 2.x sem `ConsultarSituacaoLoteRps`, que só existe na 1.00 e
/// em alguns provedores.
const fn operacoes(usuario_senha: bool) -> ProviderCapabilities {
    let mut c = ProviderCapabilities::abrasf_completo();
    c.consultar_situacao_lote = false;
    c.autenticacao = AutenticacaoSuportada {
        mtls: true,
        usuario_senha,
        token: false,
    };
    c
}

// ── Fiorilli ────────────────────────────────────────────────────────────────

const fn perfil_fiorilli() -> AbrasfProfile {
    let mut p = AbrasfProfile::v2_01();
    p.soap_style = SoapStyle::LiteralComCredenciais;
    p.namespace_servico = "http://ws.issweb.fiorilli.com.br/";
    p.soap_action_template = "{op}";
    p.nomes_operacao = NomesOperacao::InicialMinuscula;
    p
}

/// **Fiorilli** (ISSWeb) — ABRASF 2.01, a versão que o manual do provedor declara.
///
/// Exige `usuario` e `senha` em [`ProviderCtx::credenciais`]; eles vão no corpo SOAP, e não no
/// cabeçalho HTTP. A homologação é um servidor único do provedor, que só aceita os dados de teste
/// publicados por ele.
pub static FIORILLI: ProvedorTier2 = ProvedorTier2 {
    nome: "Fiorilli",
    perfil: perfil_fiorilli(),
    dialeto: Dialeto::Abrasf,
    operacoes: operacoes(true),
    municipios: &[],
    producao: None,
    homologacao: Some("http://fi1.fiorilli.com.br:5663/IssWeb-ejb/IssWebWS/IssWebWS"),
    sem_endpoint: INFORME_ENDPOINT,
    max_rps_lote: Some(50),
    esquema_reduzido: true,
};

// ── Betha ───────────────────────────────────────────────────────────────────

const fn perfil_betha() -> AbrasfProfile {
    let mut p = AbrasfProfile::v2_02();
    p.soap_style = SoapStyle::CabecDadosSemSufixo;
    p.namespace_servico = "http://www.betha.com.br/e-nota-contribuinte-ws";
    p.namespace_xml = "http://www.betha.com.br/e-nota-contribuinte-ws";
    p.soap_action_template = "";
    p.nomes_operacao = NomesOperacao::Betha;
    p
}

/// **Betha** (e-Nota Cloud) — ABRASF 2.02.
///
/// Todos os municípios usam o mesmo endereço, e ele é também o da homologação: quem escolhe o
/// ambiente é o contribuinte, no portal da Betha. Por isso [`Ambiente::Homologacao`] exige
/// `endpoint_override`; do contrário, um teste poderia gerar uma nota de verdade.
pub static BETHA: ProvedorTier2 = ProvedorTier2 {
    nome: "Betha",
    perfil: perfil_betha(),
    dialeto: Dialeto::Abrasf,
    operacoes: operacoes(false),
    municipios: &["4209300"],
    producao: Some("https://nota-eletronica.betha.cloud/rps/ws"),
    homologacao: None,
    sem_endpoint: "a Betha usa o mesmo endereço em produção e homologação, e o ambiente de testes \
                   é ativado no portal dela; depois de ativá-lo, informe o endereço em \
                   endpoint_override",
    max_rps_lote: None,
    esquema_reduzido: true,
};

// ── Pronim ──────────────────────────────────────────────────────────────────

const fn perfil_pronim(base: AbrasfProfile) -> AbrasfProfile {
    let mut p = base;
    p.soap_style = SoapStyle::XmlEnvioComCabecalho;
    p.namespace_servico = "http://tempuri.org/";
    p.soap_action_template = "http://tempuri.org/{interface}/{op}";
    p.nomes_operacao = NomesOperacao::Pronim;
    p.namespace_qualificado = false;
    p
}

const fn pronim(nome: &'static str, base: AbrasfProfile) -> ProvedorTier2 {
    let mut operacoes = operacoes(false);
    operacoes.consultar_situacao_lote = true;
    ProvedorTier2 {
        nome,
        perfil: perfil_pronim(base),
        dialeto: Dialeto::Abrasf,
        operacoes,
        municipios: &[],
        producao: None,
        homologacao: None,
        sem_endpoint: INFORME_ENDPOINT,
        max_rps_lote: None,
        esquema_reduzido: false,
    }
}

/// **Pronim** (GOVBR) — ABRASF 2.03. Para municípios na 2.02, use [`PRONIM_202`].
pub static PRONIM: ProvedorTier2 = pronim("Pronim", AbrasfProfile::v2_03());

/// **Pronim** (GOVBR) — ABRASF 2.02.
///
/// O WSDL é o mesmo nas duas versões; muda a versão no cabeçalho e no XML. Quem define qual usar
/// é o município.
pub static PRONIM_202: ProvedorTier2 = pronim("Pronim 2.02", AbrasfProfile::v2_02());

// ── EloTech ─────────────────────────────────────────────────────────────────

const fn perfil_elotech() -> AbrasfProfile {
    let mut p = AbrasfProfile::v2_03();
    p.soap_style = SoapStyle::CorpoDireto;
    p.namespace_servico = "http://shad.elotech.com.br/schemas/iss/nfse_v2_03.xsd";
    p.namespace_xml = "http://shad.elotech.com.br/schemas/iss/nfse_v2_03.xsd";
    p.namespace_qualificado = false;
    p.assinatura.assinar_rps = false;
    p.assinatura.assinar_lote = false;
    p.assinatura.assinar_cancelamento = false;
    p.assinatura.assinar_substituicao = false;
    p
}

const fn operacoes_elotech() -> ProviderCapabilities {
    let mut c = operacoes(true);
    c.emitir_unitario = false;
    c
}

/// **EloTech** (Oxy ISS) — ABRASF 2.03 com esquema próprio, descrito em
/// [`crate::abrasf::elotech`].
///
/// Exige `senha` em [`ProviderCtx::credenciais`]; `usuario` não é usado. Não há emissão unitária:
/// use `emitir_lote` com um RPS.
///
/// **As mensagens não são assinadas. Onde a prefeitura exigir a assinatura "OASIS"
/// (WS-Security), a emissão não funciona.**
pub static ELOTECH: ProvedorTier2 = ProvedorTier2 {
    nome: "EloTech",
    perfil: perfil_elotech(),
    dialeto: Dialeto::Elotech,
    operacoes: operacoes_elotech(),
    municipios: &[],
    producao: None,
    homologacao: None,
    sem_endpoint: INFORME_ENDPOINT,
    max_rps_lote: None,
    esquema_reduzido: false,
};

// ── Tributus e Sintese ──────────────────────────────────────────────────────

const fn nao_confirmado(nome: &'static str) -> ProvedorTier2 {
    ProvedorTier2 {
        nome,
        perfil: AbrasfProfile::v2_04(),
        dialeto: Dialeto::Abrasf,
        operacoes: operacoes(false),
        municipios: &[],
        producao: None,
        homologacao: None,
        sem_endpoint: INFORME_ENDPOINT,
        max_rps_lote: None,
        esquema_reduzido: false,
    }
}

/// **Tributus** — perfil ABRASF 2.04 padrão, **não confirmado com o provedor**.
///
/// A documentação técnica só está no portal fechado do provedor. O que ele declara em público é
/// que segue a ABRASF e oferece geração, substituição, cancelamento e consulta. Versão,
/// namespace, `SOAPAction` e autenticação são os do padrão: confira com o provedor antes de usar.
pub static TRIBUTUS: ProvedorTier2 = nao_confirmado("Tributus");

/// **Sintese** — perfil ABRASF 2.04 padrão, **não confirmado com o provedor**.
///
/// O provedor não publica documentação técnica. Versão, namespace, `SOAPAction`, autenticação e
/// operações são os do padrão: confira com o provedor antes de usar.
pub static SINTESE: ProvedorTier2 = nao_confirmado("Sintese");

// ── Implementação comum ─────────────────────────────────────────────────────

impl ProvedorTier2 {
    /// Perfil do motor ABRASF usado por este provedor.
    pub const fn profile(&self) -> AbrasfProfile {
        self.perfil
    }

    fn exigir(&self, disponivel: bool, operacao: &'static str) -> Result<()> {
        if disponivel {
            Ok(())
        } else {
            Err(MunError::NaoImplementado(operacao))
        }
    }

    /// Endpoint da chamada, depois de conferir o município e as credenciais.
    fn preparar(&self, ibge: Option<&str>, ctx: &ProviderCtx) -> Result<String> {
        let no_catalogo = ibge.and_then(resolve_municipio);
        let producao_do_municipio = match &no_catalogo {
            None => None,
            Some(DestinoNfse::Municipal(b)) if b.provedor == self.nome => {
                Some(b.endpoint_producao.as_str())
            }
            Some(_) => {
                return Err(MunError::Validacao(format!(
                    "o município {} não é atendido por {}",
                    ibge.unwrap_or_default(),
                    self.nome
                )));
            }
        };

        let autenticacao = self.operacoes.autenticacao;
        if !autenticacao.usuario_senha
            && !autenticacao.token
            && ctx
                .credenciais
                .as_ref()
                .is_some_and(|c| *c != Default::default())
        {
            return Err(MunError::Validacao(format!(
                "{} não tem autenticação por credenciais confirmada; remova-as do contexto",
                self.nome
            )));
        }

        let padrao = match ctx.ambiente {
            Ambiente::Producao => producao_do_municipio.or(self.producao),
            Ambiente::Homologacao => self.homologacao,
        };
        let endpoint = ctx.resolver_endpoint(padrao.unwrap_or_default());
        if endpoint.is_empty() {
            return Err(MunError::Validacao(format!(
                "{} sem endpoint para {} neste ambiente: {}",
                self.nome,
                ibge.unwrap_or("o município"),
                self.sem_endpoint
            )));
        }
        Ok(endpoint.to_owned())
    }

    fn preparar_do_ctx(&self, ctx: &ProviderCtx) -> Result<String> {
        self.preparar(ctx.codigo_municipio.as_deref(), ctx)
    }

    fn conferir_rps(&self, rps: &Rps) -> Result<()> {
        if self.esquema_reduzido && (rps.servico.nbs.is_some() || rps.intermediario.is_some()) {
            return Err(MunError::Validacao(format!(
                "o esquema de {} não aceita NBS nem intermediário com município",
                self.nome
            )));
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl MunicipalProvider for ProvedorTier2 {
    fn nome(&self) -> &'static str {
        self.nome
    }

    fn versao(&self) -> &'static str {
        self.perfil.versao.as_str()
    }

    fn capabilities(&self) -> ProviderCapabilities {
        self.operacoes
    }

    fn municipios(&self) -> &'static [&'static str] {
        self.municipios
    }

    async fn emitir(&self, input: &EmitInput, ctx: &ProviderCtx) -> Result<EmitOutput> {
        self.exigir(
            self.operacoes.emitir_unitario,
            "emitir: o provedor só emite por lote; use emitir_lote com um RPS",
        )?;
        self.conferir_rps(&input.rps)?;
        let endpoint = self.preparar(Some(&input.emitente.c_mun), ctx)?;
        abrasf::executar_gerar_nfse(input, ctx, &endpoint, &self.perfil).await
    }

    async fn emitir_lote(&self, input: &LoteInput, ctx: &ProviderCtx) -> Result<LoteOutput> {
        if input.modo_sincrono {
            self.exigir(self.operacoes.emitir_lote_sincrono, "emitir_lote síncrono")?;
        } else {
            self.exigir(
                self.operacoes.emitir_lote_assincrono,
                "emitir_lote assíncrono",
            )?;
        }
        if let Some(max) = self.max_rps_lote
            && input.rps.len() > max
        {
            return Err(MunError::Validacao(format!(
                "{} aceita no máximo {max} RPS por lote",
                self.nome
            )));
        }
        for rps in &input.rps {
            self.conferir_rps(rps)?;
        }
        let endpoint = self.preparar(Some(&input.emitente.c_mun), ctx)?;
        match self.dialeto {
            Dialeto::Abrasf => {
                abrasf::executar_enviar_lote(input, ctx, &endpoint, &self.perfil).await
            }
            Dialeto::Elotech => {
                elotech::executar_enviar_lote(input, ctx, &endpoint, &self.perfil).await
            }
        }
    }

    async fn cancelar(&self, input: &CancelInput, ctx: &ProviderCtx) -> Result<EmitOutput> {
        self.exigir(self.operacoes.cancelar, "cancelar")?;
        let ibge = ctx.codigo_municipio.as_deref().ok_or_else(|| {
            MunError::Validacao("ctx.codigo_municipio é obrigatório para cancelar NFS-e".into())
        })?;
        let endpoint = self.preparar(Some(ibge), ctx)?;
        match self.dialeto {
            Dialeto::Abrasf => {
                abrasf::executar_cancelar_nfse(input, ctx, &endpoint, ibge, &self.perfil).await
            }
            Dialeto::Elotech => {
                elotech::executar_cancelar(input, ctx, &endpoint, ibge, &self.perfil).await
            }
        }
    }

    async fn substituir(&self, input: &SubstituirInput, ctx: &ProviderCtx) -> Result<EmitOutput> {
        self.exigir(self.operacoes.substituir, "substituir")?;
        self.conferir_rps(&input.rps_substituto.rps)?;
        let endpoint = self.preparar(Some(&input.rps_substituto.emitente.c_mun), ctx)?;
        match self.dialeto {
            Dialeto::Abrasf => {
                abrasf::executar_substituir_nfse(input, ctx, &endpoint, &self.perfil).await
            }
            Dialeto::Elotech => {
                elotech::executar_substituir(input, ctx, &endpoint, &self.perfil).await
            }
        }
    }

    /// Na EloTech, `protocolo` é o número do lote.
    async fn consultar_lote(
        &self,
        protocolo: &str,
        ctx: &ProviderCtx,
    ) -> Result<ConsultaLoteOutput> {
        self.exigir(self.operacoes.consultar_lote, "consultar_lote")?;
        let endpoint = self.preparar_do_ctx(ctx)?;
        match self.dialeto {
            Dialeto::Abrasf => {
                abrasf::executar_consultar_lote(protocolo, ctx, &endpoint, &self.perfil).await
            }
            Dialeto::Elotech => {
                elotech::executar_consultar_lote(protocolo, ctx, &endpoint, &self.perfil).await
            }
        }
    }

    async fn consultar_situacao_lote(
        &self,
        protocolo: &str,
        ctx: &ProviderCtx,
    ) -> Result<SituacaoLoteOutput> {
        self.exigir(
            self.operacoes.consultar_situacao_lote,
            "consultar_situacao_lote",
        )?;
        let endpoint = self.preparar_do_ctx(ctx)?;
        abrasf::executar_consultar_situacao_lote(protocolo, ctx, &endpoint, &self.perfil).await
    }

    async fn consultar_por_rps(
        &self,
        input: &ConsultaRpsInput,
        ctx: &ProviderCtx,
    ) -> Result<EmitOutput> {
        self.exigir(self.operacoes.consultar_por_rps, "consultar_por_rps")?;
        let endpoint = self.preparar_do_ctx(ctx)?;
        match self.dialeto {
            Dialeto::Abrasf => {
                abrasf::executar_consultar_por_rps(input, ctx, &endpoint, &self.perfil).await
            }
            Dialeto::Elotech => {
                elotech::executar_consultar_por_rps(input, ctx, &endpoint, &self.perfil).await
            }
        }
    }

    async fn consultar_por_faixa(
        &self,
        input: &ConsultaFaixaInput,
        ctx: &ProviderCtx,
    ) -> Result<ConsultaListaOutput> {
        self.exigir(self.operacoes.consultar_por_faixa, "consultar_por_faixa")?;
        let endpoint = self.preparar_do_ctx(ctx)?;
        match self.dialeto {
            Dialeto::Abrasf => {
                abrasf::executar_consultar_por_faixa(input, ctx, &endpoint, &self.perfil).await
            }
            Dialeto::Elotech => {
                elotech::executar_consultar_por_faixa(input, ctx, &endpoint, &self.perfil).await
            }
        }
    }

    async fn consultar_por_periodo(
        &self,
        input: &ConsultaPeriodoInput,
        ctx: &ProviderCtx,
    ) -> Result<ConsultaListaOutput> {
        self.exigir(
            self.operacoes.consultar_por_periodo,
            "consultar_por_periodo",
        )?;
        let endpoint = self.preparar_do_ctx(ctx)?;
        match self.dialeto {
            Dialeto::Abrasf => {
                abrasf::executar_consultar_por_periodo(input, ctx, &endpoint, &self.perfil).await
            }
            Dialeto::Elotech => {
                elotech::executar_consultar_por_periodo(input, ctx, &endpoint, &self.perfil).await
            }
        }
    }
}
