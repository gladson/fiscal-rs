//! Parametrização do motor ABRASF (`AbrasfProfile`).
//!
//! Captura as dimensões reais de variação entre versões (1.00 a 2.04) e
//! provedores ABRASF (ISSNet, Giss, DSF, WebISS, SimplISS, etc.), eliminando
//! duplicação de código XML/SOAP por prefeitura.

use fiscal_crypto::certificate::SignatureAlgorithm;

use crate::error::{MunError, Result};
use crate::model::LinkParams;

/// Versão do padrão ABRASF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersaoAbrasf {
    V1_00,
    V2_00,
    V2_01,
    V2_02,
    V2_03,
    V2_04,
}

impl VersaoAbrasf {
    /// Texto da versão para cabeçalho/atributos (`"1.00"`, `"2.04"`, ...).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::V1_00 => "1.00",
            Self::V2_00 => "2.00",
            Self::V2_01 => "2.01",
            Self::V2_02 => "2.02",
            Self::V2_03 => "2.03",
            Self::V2_04 => "2.04",
        }
    }

    /// Versão do `<cabecalho versao="...">` na ABRASF.
    pub const fn versao_cabecalho(self) -> &'static str {
        match self {
            Self::V1_00 => "1.00",
            Self::V2_00 => "2.00",
            Self::V2_01 => "2.01",
            Self::V2_02 => "2.02",
            Self::V2_03 => "2.03",
            Self::V2_04 => "2.04",
        }
    }

    /// `true` para ABRASF 1.00 (que usa `<InfRps>`, `<NaturezaOperacao>` e `<TomadorServico>`).
    pub const fn e_v1(self) -> bool {
        matches!(self, Self::V1_00)
    }
}

/// Estilo de envelopamento SOAP do payload ABRASF.
///
/// Pode ganhar variantes: fora do crate, um `match` precisa do braço `_`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SoapStyle {
    /// Envia `<nfseCabecMsg>` e `<nfseDadosMsg>` com XML escapado (padrão ISSNet, Giss, WebISS, ABRASF 2.02/2.04).
    CabecDadosEscapado,
    /// Insere o elemento `*Envio` diretamente no corpo SOAP (ex.: DSF ABRASF 2.03).
    LiteralInline,
    /// Igual a [`Self::CabecDadosEscapado`], mas o elemento da operação não leva o sufixo
    /// `Request` (Betha).
    CabecDadosSemSufixo,
    /// Elemento `*Envio` inline, seguido de `<username>` e `<password>` dentro da operação
    /// (Fiorilli).
    LiteralComCredenciais,
    /// Payload escapado em `<xmlEnvio>` e `<cabecalho>` no `soap:Header` (Pronim).
    XmlEnvioComCabecalho,
    /// Elemento `*Envio` como filho direto do `soap:Body`, sem elemento de operação (EloTech).
    CorpoDireto,
}

impl SoapStyle {
    /// `true` quando usuário e senha vão no corpo SOAP. Nesse caso o transporte não os
    /// repete no cabeçalho HTTP `Authorization`.
    pub const fn credenciais_no_corpo(self) -> bool {
        matches!(self, Self::LiteralComCredenciais | Self::CorpoDireto)
    }
}

/// Como o WSDL do provedor nomeia as operações ABRASF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NomesOperacao {
    /// Nomes da ABRASF (`GerarNfse`, `RecepcionarLoteRps`, ...).
    Abrasf,
    /// Nomes da ABRASF com inicial minúscula (`gerarNfse`; Fiorilli).
    InicialMinuscula,
    /// A consulta por faixa se chama `ConsultarNfseFaixa` (Betha).
    Betha,
    /// O lote síncrono se chama `EnviarLoteRpsSincrono` (Pronim).
    Pronim,
}

impl NomesOperacao {
    /// Converte o nome ABRASF da operação para o nome usado no WSDL do provedor.
    pub fn nome(self, operacao: &str) -> String {
        match (self, operacao) {
            (Self::InicialMinuscula, op) => {
                let mut letras = op.chars();
                letras
                    .next()
                    .map(|c| c.to_ascii_lowercase())
                    .into_iter()
                    .chain(letras)
                    .collect()
            }
            (Self::Betha, "ConsultarNfsePorFaixa") => "ConsultarNfseFaixa".into(),
            (Self::Pronim, "RecepcionarLoteRpsSincrono") => "EnviarLoteRpsSincrono".into(),
            (_, op) => op.to_owned(),
        }
    }
}

/// Versão do envelope SOAP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoapVersion {
    /// SOAP 1.1 (`text/xml; charset=utf-8` + cabeçalho `SOAPAction`).
    Soap11,
    /// SOAP 1.2 (`application/soap+xml; charset=utf-8`).
    Soap12,
}

/// Formato de datas nos elementos `DataEmissao` / `Competencia`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatoDataAbrasf {
    /// Apenas data civil `AAAA-MM-DD`.
    Data,
    /// Data e hora sem fuso `AAAA-MM-DDTHH:MM:SS` (usado na ABRASF 1.00 e alguns provedores 2.00).
    DataHora,
}

/// Regras de assinatura XMLDSig por tipo de nó.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssinaturaRegras {
    /// Assinar cada `<Rps>` (`InfDeclaracaoPrestacaoServico` ou `InfRps`).
    pub assinar_rps: bool,
    /// Assinar `<LoteRps>` nos envios de lote.
    pub assinar_lote: bool,
    /// Assinar `<InfPedidoCancelamento>` no cancelamento.
    pub assinar_cancelamento: bool,
    /// Assinar `<SubstituicaoNfse>` na substituição.
    pub assinar_substituicao: bool,
    /// Algoritmo de digest/assinatura XMLDSig (SHA-1 ou SHA-256).
    pub algoritmo: SignatureAlgorithm,
}

impl Default for AssinaturaRegras {
    fn default() -> Self {
        Self {
            assinar_rps: true,
            assinar_lote: true,
            assinar_cancelamento: true,
            assinar_substituicao: true,
            algoritmo: SignatureAlgorithm::Sha1,
        }
    }
}

/// Perfil completo de um provedor ABRASF.
///
/// Pode ganhar campos. Para criar um perfil próprio, comece por [`AbrasfProfile::novo`] e troque
/// só o que muda no provedor, com os métodos `com_*`:
///
/// ```
/// use fiscal_nfse_mun::abrasf::{
///     AbrasfProfile, AssinaturaRegras, SoapStyle, VersaoAbrasf, transport::montar_envelope_soap,
/// };
///
/// let perfil = AbrasfProfile::novo(VersaoAbrasf::V2_02)
///     .com_soap_style(SoapStyle::CabecDadosSemSufixo)
///     .com_namespace_servico("http://nfse.exemplo.gov.br/ws")
///     .com_soap_action("http://nfse.exemplo.gov.br/ws/{op}")
///     .com_assinatura(AssinaturaRegras {
///         assinar_lote: false,
///         ..Default::default()
///     });
///
/// assert_eq!(
///     perfil.soap_action("GerarNfse"),
///     "http://nfse.exemplo.gov.br/ws/GerarNfse"
/// );
/// let envelope = montar_envelope_soap("GerarNfse", "<GerarNfseEnvio/>", &perfil)?;
/// assert!(envelope.contains("<nfse:GerarNfse><nfseCabecMsg>"));
/// # Ok::<(), fiscal_nfse_mun::MunError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct AbrasfProfile {
    /// 1. Versão ABRASF (1.00 a 2.04).
    pub versao: VersaoAbrasf,
    /// 2. Estilo do envelope SOAP (escapado com cabec/dados vs. literal inline).
    pub soap_style: SoapStyle,
    /// Versão SOAP (1.1 ou 1.2).
    pub soap_version: SoapVersion,
    /// 3. Template de `SOAPAction` (suporta `{op}`, ex.: `"http://nfse.abrasf.org.br/{op}"` ou `""`).
    ///
    /// `{interface}` vira `INFSEConsultas` nas consultas e `INFSEGeracao` nas demais (Pronim).
    pub soap_action_template: &'static str,
    /// Nomes das operações no WSDL do provedor.
    pub nomes_operacao: NomesOperacao,
    /// Namespace do serviço SOAP (ex.: `"http://nfse.abrasf.org.br"`).
    pub namespace_servico: &'static str,
    /// Namespace dos schemas XML (ex.: `"http://www.abrasf.org.br/nfse.xsd"`).
    pub namespace_xml: &'static str,
    /// 4. Regras de assinatura de nós e algoritmo (SHA-1 / SHA-256).
    pub assinatura: AssinaturaRegras,
    /// 5. Quirk `Dividir100`: quando `true`, converte `"2.00"` em `"0.0200"` (ex.: Giss).
    pub aliquota_dividir_100: bool,
    /// 6. Formato de data (`AAAA-MM-DD` vs `AAAA-MM-DDTHH:MM:SS`).
    pub formato_data: FormatoDataAbrasf,
    /// 7. Quando `true`, qualifica o elemento raiz com prefixo `nfse:` (`elementFormDefault="unqualified"`).
    pub namespace_qualificado: bool,
    /// 8. Template opcional para geração determinística de link (`{numero}`, `{codigo}`, `{cnpj}`, `{im}`, `{ibge}`).
    pub link_template: Option<&'static str>,
}

impl AbrasfProfile {
    /// Perfil padrão da versão informada, igual ao preset dela ([`Self::v2_04`] e os demais).
    pub const fn novo(versao: VersaoAbrasf) -> Self {
        match versao {
            VersaoAbrasf::V1_00 => Self::v1_00(),
            VersaoAbrasf::V2_00 => Self::v2_00(),
            VersaoAbrasf::V2_01 => Self::v2_01(),
            VersaoAbrasf::V2_02 => Self::v2_02(),
            VersaoAbrasf::V2_03 => Self::v2_03(),
            VersaoAbrasf::V2_04 => Self::v2_04(),
        }
    }

    /// Troca o estilo do envelope SOAP.
    #[must_use]
    pub const fn com_soap_style(mut self, estilo: SoapStyle) -> Self {
        self.soap_style = estilo;
        self
    }

    /// Troca a versão do SOAP.
    #[must_use]
    pub const fn com_soap_version(mut self, versao: SoapVersion) -> Self {
        self.soap_version = versao;
        self
    }

    /// Troca o template de `SOAPAction` (`{op}` vira o nome da operação; `""` envia vazio).
    #[must_use]
    pub const fn com_soap_action(mut self, template: &'static str) -> Self {
        self.soap_action_template = template;
        self
    }

    /// Troca os nomes das operações no WSDL.
    #[must_use]
    pub const fn com_nomes_operacao(mut self, nomes: NomesOperacao) -> Self {
        self.nomes_operacao = nomes;
        self
    }

    /// Troca o namespace do serviço SOAP.
    #[must_use]
    pub const fn com_namespace_servico(mut self, namespace: &'static str) -> Self {
        self.namespace_servico = namespace;
        self
    }

    /// Troca o namespace dos schemas XML.
    #[must_use]
    pub const fn com_namespace_xml(mut self, namespace: &'static str) -> Self {
        self.namespace_xml = namespace;
        self
    }

    /// Define se o elemento raiz leva o prefixo `nfse:`.
    #[must_use]
    pub const fn com_namespace_qualificado(mut self, qualificado: bool) -> Self {
        self.namespace_qualificado = qualificado;
        self
    }

    /// Troca as regras de assinatura.
    #[must_use]
    pub const fn com_assinatura(mut self, regras: AssinaturaRegras) -> Self {
        self.assinatura = regras;
        self
    }

    /// Define se a alíquota vai dividida por 100 (`"2.00"` vira `"0.0200"`).
    #[must_use]
    pub const fn com_aliquota_dividir_100(mut self, dividir: bool) -> Self {
        self.aliquota_dividir_100 = dividir;
        self
    }

    /// Troca o formato das datas.
    #[must_use]
    pub const fn com_formato_data(mut self, formato: FormatoDataAbrasf) -> Self {
        self.formato_data = formato;
        self
    }

    /// Define o template do link da nota (`{numero}`, `{codigo}`, `{cnpj}`, `{im}` e `{ibge}`).
    #[must_use]
    pub const fn com_link_template(mut self, template: &'static str) -> Self {
        self.link_template = Some(template);
        self
    }

    /// Preset ABRASF 2.04 padrão (`CabecDadosEscapado`, SOAP 1.1).
    pub const fn v2_04() -> Self {
        Self {
            versao: VersaoAbrasf::V2_04,
            soap_style: SoapStyle::CabecDadosEscapado,
            soap_version: SoapVersion::Soap11,
            soap_action_template: "http://nfse.abrasf.org.br/{op}",
            nomes_operacao: NomesOperacao::Abrasf,
            namespace_servico: "http://nfse.abrasf.org.br",
            namespace_xml: "http://www.abrasf.org.br/nfse.xsd",
            assinatura: AssinaturaRegras {
                assinar_rps: true,
                assinar_lote: true,
                assinar_cancelamento: true,
                assinar_substituicao: true,
                algoritmo: SignatureAlgorithm::Sha1,
            },
            aliquota_dividir_100: false,
            formato_data: FormatoDataAbrasf::Data,
            namespace_qualificado: false,
            link_template: None,
        }
    }

    /// Preset ABRASF 2.03 (`LiteralInline`, `nfse:` qualificado na raiz — compatível com XSD DSF 2.03).
    pub const fn v2_03() -> Self {
        Self {
            versao: VersaoAbrasf::V2_03,
            soap_style: SoapStyle::LiteralInline,
            soap_version: SoapVersion::Soap11,
            soap_action_template: "",
            nomes_operacao: NomesOperacao::Abrasf,
            namespace_servico: "http://nfse.abrasf.org.br",
            namespace_xml: "http://www.abrasf.org.br/nfse.xsd",
            assinatura: AssinaturaRegras {
                assinar_rps: true,
                assinar_lote: true,
                assinar_cancelamento: true,
                assinar_substituicao: true,
                algoritmo: SignatureAlgorithm::Sha1,
            },
            aliquota_dividir_100: false,
            formato_data: FormatoDataAbrasf::Data,
            namespace_qualificado: true,
            link_template: None,
        }
    }

    /// Preset ABRASF 2.02 (`CabecDadosEscapado`, SOAP 1.1 — base para WebISS).
    pub const fn v2_02() -> Self {
        Self {
            versao: VersaoAbrasf::V2_02,
            ..Self::v2_04()
        }
    }

    /// Preset ABRASF 2.01 (`CabecDadosEscapado`, SOAP 1.1).
    pub const fn v2_01() -> Self {
        Self {
            versao: VersaoAbrasf::V2_01,
            ..Self::v2_04()
        }
    }

    /// Preset ABRASF 2.00 (`CabecDadosEscapado`, SOAP 1.1).
    pub const fn v2_00() -> Self {
        Self {
            versao: VersaoAbrasf::V2_00,
            ..Self::v2_04()
        }
    }

    /// Preset ABRASF 1.00 (`InfRps`, `NaturezaOperacao`, `DataHora`).
    pub const fn v1_00() -> Self {
        Self {
            versao: VersaoAbrasf::V1_00,
            formato_data: FormatoDataAbrasf::DataHora,
            ..Self::v2_04()
        }
    }

    /// Resolve o `SOAPAction` para o nome ABRASF da operação.
    pub fn soap_action(&self, operacao: &str) -> String {
        let interface = if operacao.starts_with("Consultar") {
            "INFSEConsultas"
        } else {
            "INFSEGeracao"
        };
        self.soap_action_template
            .replace("{interface}", interface)
            .replace("{op}", &self.nomes_operacao.nome(operacao))
    }

    /// Formata a data conforme `formato_data` do perfil.
    pub fn formatar_data(&self, iso: &str) -> String {
        let data = iso.split('T').next().unwrap_or(iso);
        match self.formato_data {
            FormatoDataAbrasf::Data => data.to_owned(),
            FormatoDataAbrasf::DataHora => {
                if let Some((_, hora)) = iso.split_once('T') {
                    // Remove fuso horário se presente (ex.: "10:00:00-03:00" -> "10:00:00").
                    let limpa = hora
                        .split(['+', '-', 'Z'])
                        .next()
                        .filter(|h| !h.is_empty())
                        .unwrap_or("00:00:00");
                    format!("{data}T{limpa}")
                } else {
                    format!("{data}T00:00:00")
                }
            }
        }
    }

    /// Formata a alíquota do ISS sem ponto flutuante.
    ///
    /// Quando `aliquota_dividir_100 = true`, converte `"2.00"` → `"0.0200"`,
    /// `"5"` → `"0.0500"`, `"2.5"` → `"0.0250"`. Caso contrário, normaliza o
    /// percentual com vírgula convertida para ponto (ex.: `"2.00"`).
    pub fn formatar_aliquota(&self, percentual: &str) -> Result<String> {
        let texto = percentual.trim().replace(',', ".");
        let (inteiro, casas) = texto.split_once('.').unwrap_or((&texto, "0"));
        let digitos = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if !digitos(inteiro) || !digitos(casas) {
            return Err(MunError::Validacao(format!(
                "alíquota do ISS inválida: {percentual:?}"
            )));
        }
        let significativas = casas.trim_end_matches('0');
        if significativas.len() > 2 {
            return Err(MunError::Validacao(format!(
                "alíquota do ISS com mais de duas casas decimais: {percentual:?}"
            )));
        }
        let centesimos: u32 = format!("{inteiro}{significativas:0<2}")
            .parse()
            .ok()
            .filter(|c| *c <= 10_000)
            .ok_or_else(|| {
                MunError::Validacao(format!(
                    "alíquota do ISS fora da faixa 0..100: {percentual:?}"
                ))
            })?;

        if self.aliquota_dividir_100 {
            Ok(format!(
                "{}.{:04}",
                centesimos / 10_000,
                centesimos % 10_000
            ))
        } else {
            Ok(format!("{}.{:02}", centesimos / 100, centesimos % 100))
        }
    }

    /// Monta o link determinístico de visualização quando `link_template` está definido.
    pub fn gerar_link(&self, params: &LinkParams) -> Option<String> {
        let tpl = self.link_template?;
        let codigo = params.codigo_verificacao.as_deref().unwrap_or("");
        let im = params.inscricao_municipal.as_deref().unwrap_or("");
        let cnpj: String = params
            .cnpj_prestador
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();
        Some(
            tpl.replace("{numero}", &params.numero_nfse)
                .replace("{codigo}", codigo)
                .replace("{cnpj}", &cnpj)
                .replace("{im}", im)
                .replace("{ibge}", &params.codigo_municipio),
        )
    }
}
