//! Dados do DANFSe, do padrão nacional e dos sistemas municipais.

mod abrasf_ibs_cbs;
mod municipal;
mod national;

use fiscal_core::newtypes::Cents;
use fiscal_core::state_codes::IBGE_TO_UF;
use fiscal_core::xml_parser::XmlNode;
use fiscal_nfse_mun::catalog::obter_info_municipio;

use crate::{PdfError, format};

/// O que é impresso no DANFSe.
///
/// Vem do XML, com [`from_xml`](Self::from_xml), ou é montado a partir de [`Default`]. Os
/// campos de texto trazem a descrição impressa, e não o código do leiaute. As datas ficam como
/// no XML.
///
/// O XML só traz o código IBGE de alguns municípios. O nome sai do próprio documento ou do
/// catálogo do `fiscalbr-nfse-mun`, e fica vazio se não estiver em nenhum dos dois. Preencha
/// [`DanfseParty::city`] para imprimi-lo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfseDoc {
    /// A nota é de um sistema municipal, e não do padrão nacional.
    pub municipal: bool,
    /// Chave de acesso do padrão nacional, com 50 posições.
    pub access_key: String,
    /// Número da nota.
    pub number: String,
    /// Código de verificação dos sistemas municipais.
    pub verification_code: String,
    /// Data de competência.
    pub competence: String,
    /// Data e hora da emissão da nota.
    pub issued_at: String,
    /// Número da DPS ou do RPS.
    pub dps_number: String,
    /// Série da DPS ou do RPS.
    pub dps_series: String,
    /// Data e hora da emissão da DPS ou do RPS.
    pub dps_issued_at: String,
    /// Quem emitiu: prestador, tomador ou intermediário.
    pub issued_by: String,
    /// Situação da nota.
    pub status: String,
    /// Finalidade da emissão.
    pub purpose: String,
    /// Município emissor e UF.
    pub city: String,
    /// Ambiente gerador.
    pub generator: String,
    /// Nota de homologação, sem validade jurídica.
    pub homologation: bool,
    /// A nota foi cancelada.
    pub cancelled: bool,
    /// A nota foi substituída.
    pub replaced: bool,
    /// Conteúdo do QR Code: o endereço da consulta pública.
    pub consult_url: Option<String>,
    /// Prestador do serviço.
    pub provider: DanfseParty,
    /// Situação do prestador no Simples Nacional.
    pub simples: String,
    /// Regime de apuração dos tributos pelo Simples Nacional.
    pub simples_regime: String,
    /// Tomador. `None` se não foi identificado.
    pub customer: Option<DanfseParty>,
    /// Destinatário da operação.
    pub recipient: DanfseRecipient,
    /// Intermediário. `None` se não foi identificado.
    pub intermediary: Option<DanfseParty>,
    /// Serviço prestado.
    pub service: DanfseService,
    /// Tributação municipal. `None` se a operação não está sujeita ao ISSQN.
    pub issqn: Option<DanfseIssqn>,
    /// Tributação federal, exceto a CBS.
    pub federal: DanfseFederal,
    /// Tributação do IBS e da CBS.
    pub ibs_cbs: Option<DanfseIbsCbs>,
    /// Totais.
    pub totals: DanfseTotals,
    /// Informações complementares.
    pub additional_info: Vec<String>,
    /// Totais aproximados dos tributos, da Lei 12.741/2012.
    pub approximate_taxes: String,
}

/// Destinatário da operação.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum DanfseRecipient {
    /// Não identificado na nota.
    #[default]
    Unknown,
    /// O próprio tomador.
    Customer,
    /// Outra pessoa.
    Other(Box<DanfseParty>),
}

/// Prestador, tomador, destinatário ou intermediário.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfseParty {
    /// CNPJ, CPF ou documento estrangeiro, sem máscara.
    pub tax_id: String,
    /// Inscrição municipal.
    pub municipal_tax_id: String,
    /// Nome ou razão social.
    pub name: String,
    /// Telefone, sem máscara.
    pub phone: String,
    /// E-mail.
    pub email: String,
    /// Logradouro, número, complemento e bairro.
    pub address: String,
    /// Município.
    pub city: String,
    /// Sigla da UF.
    pub state: String,
    /// Código IBGE do município.
    pub city_code: String,
    /// CEP, sem máscara, ou código postal estrangeiro.
    pub zip_code: String,
}

/// Serviço prestado.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfseService {
    /// Código de tributação nacional ou item da lista e código municipal.
    pub code: String,
    /// Descrição do código de tributação.
    pub code_description: String,
    /// Código da NBS.
    pub nbs: String,
    /// Local da prestação.
    pub place: String,
    /// Descrição do serviço, com as quebras de linha do XML.
    pub description: String,
}

/// Tributação municipal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfseIssqn {
    /// Tipo de tributação.
    pub kind: String,
    /// Município da incidência.
    pub place: String,
    /// Regime especial de tributação.
    pub special_regime: String,
    /// Tipo de imunidade.
    pub immunity: String,
    /// Suspensão da exigibilidade.
    pub suspension: String,
    /// Número do processo da suspensão.
    pub suspension_process: String,
    /// Benefício municipal.
    pub benefit: String,
    /// Valor do benefício municipal.
    pub benefit_value: Option<Cents>,
    /// Deduções e reduções da base.
    pub deductions: Option<Cents>,
    /// Base de cálculo.
    pub base: Option<Cents>,
    /// Alíquota em percentual, com ponto decimal.
    pub rate: Option<String>,
    /// Quem retém o imposto.
    pub withholding: String,
    /// Valor do imposto.
    pub value: Option<Cents>,
}

/// Tributação federal, exceto a CBS.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfseFederal {
    /// IRRF.
    pub irrf: Option<Cents>,
    /// Contribuição previdenciária retida.
    pub social_security: Option<Cents>,
    /// Contribuições sociais retidas.
    pub contributions: Option<Cents>,
    /// Quais contribuições sociais foram retidas.
    pub contributions_kind: String,
    /// PIS.
    pub pis: Option<Cents>,
    /// COFINS.
    pub cofins: Option<Cents>,
}

/// Tributação do IBS e da CBS. As alíquotas são percentuais, com ponto decimal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfseIbsCbs {
    /// Código da situação tributária.
    pub cst: String,
    /// Classificação tributária.
    pub c_class_trib: String,
    /// Indicador da operação.
    pub operation: String,
    /// Município da incidência, com o código IBGE.
    pub place: String,
    /// Exclusões e reduções da base.
    pub exclusions: Option<Cents>,
    /// Base de cálculo.
    pub base: Option<Cents>,
    /// IBS do Estado.
    pub state: DanfseIbsCbsTax,
    /// IBS do Município.
    pub city: DanfseIbsCbsTax,
    /// CBS.
    pub cbs: DanfseIbsCbsTax,
    /// Total do IBS.
    pub ibs_total: Option<Cents>,
}

/// Alíquotas e valor de um dos tributos da reforma.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfseIbsCbsTax {
    /// Alíquota.
    pub rate: Option<String>,
    /// Redução da alíquota.
    pub reduction: Option<String>,
    /// Alíquota efetiva.
    pub effective_rate: Option<String>,
    /// Valor apurado.
    pub value: Option<Cents>,
}

/// Totais da nota.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfseTotals {
    /// Valor do serviço.
    pub service: Option<Cents>,
    /// Desconto incondicionado.
    pub unconditional_discount: Option<Cents>,
    /// Desconto condicionado.
    pub conditional_discount: Option<Cents>,
    /// Total das retenções.
    pub withholdings: Option<Cents>,
    /// Valor líquido.
    pub net: Option<Cents>,
    /// IBS mais CBS.
    pub ibs_cbs: Option<Cents>,
    /// Valor líquido mais IBS e CBS.
    pub net_with_ibs_cbs: Option<Cents>,
}

impl DanfseDoc {
    /// Lê uma NFS-e do padrão nacional (`<NFSe>`, leiautes 1.01 e 1.02), do padrão ABRASF
    /// (`<CompNfse>` ou `<Nfse>`) ou da Prefeitura de São Paulo (`<NFe>` com `<ChaveNFe>`).
    ///
    /// Nos sistemas municipais, a nota pode estar dentro da resposta do serviço, desde que
    /// seja a única.
    ///
    /// O cancelamento sai do XML nos sistemas municipais. No padrão nacional ele é um evento à
    /// parte: informe em [`cancelled`](Self::cancelled).
    ///
    /// # Errors
    ///
    /// Devolve [`PdfError::InvalidXml`] se o XML não tiver uma NFS-e, se tiver mais de uma ou
    /// se um valor não couber no seu tipo.
    pub fn from_xml(xml: &str) -> Result<Self, PdfError> {
        let root = XmlNode::parse(xml)?;
        if root.name() == "NFSe" {
            return national::read(xml, &root);
        }
        let mut notes = Vec::new();
        collect(&root, &mut notes);
        match notes.as_slice() {
            [note] => municipal::read(note),
            [] => Err(invalid("não tem uma NFS-e")),
            notes => Err(invalid(&format!(
                "tem {} notas; gere um PDF para cada uma",
                notes.len()
            ))),
        }
    }
}

/// Notas municipais do documento, sem entrar na que já foi achada.
fn collect<'a>(node: &'a XmlNode, found: &mut Vec<&'a XmlNode>) {
    let note = match node.name() {
        "CompNfse" | "Nfse" | "InfNfse" => true,
        "NFe" => node.child("ChaveNFe").is_some(),
        _ => false,
    };
    if note {
        found.push(node);
    } else {
        for child in node.children() {
            collect(child, found);
        }
    }
}

fn invalid(message: &str) -> PdfError {
    PdfError::InvalidXml(message.to_owned())
}

/// Valor de um filho, ou vazio.
fn text(node: Option<&XmlNode>, name: &str) -> String {
    node.and_then(|n| n.string(name)).unwrap_or_default()
}

/// Valor de um filho em reais.
fn cents(node: Option<&XmlNode>, name: &str) -> Result<Option<Cents>, PdfError> {
    let value = node.and_then(|n| n.value(name));
    value.map(|v| format::cents(name, v)).transpose()
}

/// Soma dos valores presentes, ou `None` se não há nenhum.
fn sum(values: &[Option<Cents>]) -> Option<Cents> {
    let present: Vec<i64> = values.iter().flatten().map(|v| v.0).collect();
    (!present.is_empty()).then(|| Cents(present.iter().sum()))
}

/// Sigla da UF de um código IBGE de município.
fn state(city_code: &str) -> String {
    let state = city_code.get(..2).and_then(|code| IBGE_TO_UF.get(code));
    state.map(ToString::to_string).unwrap_or_default()
}

/// Nome do município no catálogo.
fn catalog_name(city_code: &str) -> String {
    obter_info_municipio(city_code).map_or_else(String::new, |m| m.nome)
}
