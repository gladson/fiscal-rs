use fiscal_core::FiscalDateTime;
use fiscal_core::newtypes::Cents;
use fiscal_core::tax_ibs_cbs::{GIbsCbsData, GIbsCbsMonoData, IbsCbsTotData};
use fiscal_core::tax_is::IsData;
use fiscal_core::types::{
    AdditionalInfo, EmissionType, InvoiceBuildData, InvoiceItemData, IssuerData, LocationData,
    PaymentData, RecipientData, ReferenceDoc, SefazEnvironment, TaxRegime, TransportData,
};
use fiscal_core::xml_parser::{ParsedItemDetail, ParsedNFe, ParsedTotals, parse_nfe_xml};

use crate::PdfError;
use crate::format;

/// Dados impressos no DANFE e no DANFCE.
///
/// Venha do XML, com [`from_xml`](Self::from_xml) ou [`TryFrom<&ParsedNFe>`], ou monte a partir
/// de [`Default`] para visualizar antes de emitir. Os campos são livres: dá para trocar o
/// preço de um item ou acrescentar uma observação antes de gerar o PDF.
///
/// ```
/// use fiscal_pdf::{DanfeDoc, DanfeItem, DanfeOptions, render_danfe};
/// use fiscal_core::newtypes::Cents;
///
/// let mut item = DanfeItem::default();
/// item.description = "Caneta azul".into();
/// item.quantity = "10".into();
/// item.unit_price = "1.50".into();
/// item.total = Cents(1_500);
///
/// let mut nota = DanfeDoc::default();
/// nota.issuer.name = "Papelaria Exemplo".into();
/// nota.items.push(item);
/// nota.total = Cents(1_500);
///
/// // Sem protocolo, sai com a marca d'água "SEM VALOR FISCAL".
/// let pdf = render_danfe(&nota, &DanfeOptions::default())?;
/// assert!(pdf.starts_with(b"%PDF-"));
/// # Ok::<(), fiscal_pdf::PdfError>(())
/// ```
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct DanfeDoc {
    /// Chave de acesso. Vazia, o código de barras não é impresso.
    pub access_key: String,
    /// Série.
    pub series: u32,
    /// Número.
    pub number: u32,
    /// `true` para nota de entrada (`tpNF` 0).
    pub inbound: bool,
    /// Natureza da operação.
    pub operation_nature: String,
    /// `true` para nota emitida em homologação.
    pub homologation: bool,
    /// `true` se a nota pede impressão em paisagem (`tpImp` 2).
    pub landscape: bool,
    /// Forma de emissão.
    pub emission_type: EmissionType,
    /// Entrada em contingência e o motivo.
    pub contingency: Option<(FiscalDateTime, String)>,
    /// Emissão.
    pub issued_at: Option<FiscalDateTime>,
    /// Saída ou entrada da mercadoria.
    pub exit_at: Option<FiscalDateTime>,
    /// Protocolo de autorização ou de denegação.
    pub protocol: Option<DanfeProtocol>,
    /// `true` se a nota foi cancelada.
    pub cancelled: bool,
    /// Emitente.
    pub issuer: DanfeParty,
    /// Regime tributário do emitente (`CRT`).
    pub tax_regime: Option<TaxRegime>,
    /// Destinatário ou remetente. Na NFC-e, o consumidor, se identificado.
    pub recipient: Option<DanfeParty>,
    /// Fatura, em texto.
    pub invoice: Option<String>,
    /// Duplicatas.
    pub installments: Vec<DanfeInstallment>,
    /// Totais de produtos, ICMS e IPI.
    pub totals: ParsedTotals,
    /// Totais do IBS, da CBS e do Imposto Seletivo.
    pub reform_totals: Option<DanfeReformTotals>,
    /// Valor total da nota: `vNFTot` se informado, senão `vNF`.
    pub total: Cents,
    /// Totais do ISSQN.
    pub issqn: Option<DanfeIssqn>,
    /// Transporte.
    pub transport: DanfeTransport,
    /// Itens.
    pub items: Vec<DanfeItem>,
    /// Pagamentos.
    pub payments: Vec<DanfePayment>,
    /// Troco.
    pub change: Option<Cents>,
    /// Informações complementares, uma por linha.
    pub additional_info: Vec<String>,
    /// Conteúdo do QR Code.
    pub qr_code: Option<String>,
    /// Endereço de consulta pela chave.
    pub consult_url: Option<String>,
}

/// Protocolo da SEFAZ.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfeProtocol {
    /// Número.
    pub number: String,
    /// Data e hora.
    pub at: FiscalDateTime,
    /// `true` se o uso da nota foi denegado.
    pub denied: bool,
}

impl DanfeProtocol {
    /// Protocolo de autorização.
    pub fn new(number: impl Into<String>, at: FiscalDateTime) -> Self {
        Self {
            number: number.into(),
            at,
            denied: false,
        }
    }
}

/// Emitente, destinatário ou transportador.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfeParty {
    /// CNPJ, CPF ou documento estrangeiro, sem máscara.
    pub tax_id: String,
    /// Razão social ou nome.
    pub name: String,
    /// Inscrição estadual.
    pub state_tax_id: String,
    /// Inscrição estadual do substituto tributário.
    pub substitute_tax_id: String,
    /// Inscrição municipal.
    pub municipal_tax_id: String,
    /// Logradouro, número e complemento.
    pub address: String,
    /// Bairro.
    pub district: String,
    /// Município.
    pub city: String,
    /// UF.
    pub state: String,
    /// CEP, sem máscara.
    pub zip_code: String,
    /// Telefone, sem máscara.
    pub phone: String,
}

/// Duplicata.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfeInstallment {
    /// Número.
    pub number: String,
    /// Vencimento, em `AAAA-MM-DD`.
    pub due_date: String,
    /// Valor.
    pub value: Cents,
}

/// Totais dos tributos da reforma. `None` é campo ausente no XML.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfeReformTotals {
    /// CBS.
    pub v_cbs: Option<Cents>,
    /// IBS da UF.
    pub v_ibs_uf: Option<Cents>,
    /// IBS do município.
    pub v_ibs_mun: Option<Cents>,
    /// Imposto Seletivo.
    pub v_is: Option<Cents>,
    /// IBS monofásico.
    pub v_ibs_mono: Option<Cents>,
    /// CBS monofásica.
    pub v_cbs_mono: Option<Cents>,
    /// IBS monofásico por retenção.
    pub v_ibs_mono_reten: Option<Cents>,
    /// CBS monofásica por retenção.
    pub v_cbs_mono_reten: Option<Cents>,
}

/// Totais do ISSQN.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfeIssqn {
    /// Total dos serviços.
    pub v_serv: Option<Cents>,
    /// Base de cálculo.
    pub v_bc: Option<Cents>,
    /// ISSQN.
    pub v_iss: Option<Cents>,
}

/// Transporte.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfeTransport {
    /// Modalidade do frete (`modFrete`).
    pub freight_mode: String,
    /// Transportador.
    pub carrier: Option<DanfeParty>,
    /// Registro na ANTT.
    pub rntc: String,
    /// Placa do veículo.
    pub plate: String,
    /// UF da placa.
    pub plate_state: String,
    /// Volumes.
    pub volumes: Vec<DanfeVolume>,
}

/// Volume transportado, com os textos já no formato impresso.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfeVolume {
    /// Quantidade.
    pub quantity: String,
    /// Espécie.
    pub species: String,
    /// Marca.
    pub brand: String,
    /// Numeração.
    pub number: String,
    /// Peso bruto, em quilos.
    pub gross_weight: String,
    /// Peso líquido, em quilos.
    pub net_weight: String,
}

/// Pagamento.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfePayment {
    /// Meio de pagamento, por extenso.
    pub method: String,
    /// Valor.
    pub value: Cents,
}

/// Item.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfeItem {
    /// Código do produto.
    pub code: String,
    /// Descrição.
    pub description: String,
    /// Linhas impressas abaixo da descrição, como `infAdProd` e lotes.
    pub notes: Vec<String>,
    /// NCM.
    pub ncm: String,
    /// Origem e CST ou CSOSN do ICMS.
    pub cst: String,
    /// CFOP.
    pub cfop: String,
    /// Classificação tributária do IBS e da CBS.
    pub c_class_trib: String,
    /// Unidade.
    pub unit: String,
    /// Quantidade, como no XML: ponto decimal e sem milhar.
    pub quantity: String,
    /// Valor unitário, como no XML.
    pub unit_price: String,
    /// Valor total, antes de desconto e acréscimos.
    pub total: Cents,
    /// Frete.
    pub freight: Cents,
    /// Seguro.
    pub insurance: Cents,
    /// Desconto.
    pub discount: Cents,
    /// Outras despesas.
    pub other: Cents,
    /// `true` se o item não entra no total da nota (`indTot` 0).
    pub out_of_total: bool,
    /// Tributos do item.
    pub taxes: Vec<DanfeTax>,
}

/// Tributo de um item.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfeTax {
    /// Qual tributo.
    pub kind: DanfeTaxKind,
    /// Base, como no XML: em reais ou, com alíquota por unidade, em quantidade.
    pub base: Option<String>,
    /// Alíquota, como no XML.
    pub rate: Option<String>,
    /// Unidade da alíquota específica, em reais por unidade. `None` é percentual.
    pub per_unit: Option<String>,
    /// Valor.
    pub value: Option<Cents>,
}

/// Tributos impressos por item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DanfeTaxKind {
    /// ICMS próprio.
    Icms,
    /// ICMS por substituição tributária.
    IcmsSt,
    /// ICMS monofásico.
    IcmsMono,
    /// ICMS monofásico sujeito a retenção.
    IcmsMonoReten,
    /// ICMS monofásico já retido.
    IcmsMonoRet,
    /// IPI.
    Ipi,
    /// IBS da UF.
    IbsUf,
    /// IBS do município.
    IbsMun,
    /// CBS.
    Cbs,
    /// Imposto Seletivo.
    Is,
    /// IBS monofásico.
    IbsMono,
    /// CBS monofásica.
    CbsMono,
    /// IBS monofásico sujeito a retenção.
    IbsMonoReten,
    /// CBS monofásica sujeita a retenção.
    CbsMonoReten,
    /// IBS monofásico já retido.
    IbsMonoRet,
    /// CBS monofásica já retida.
    CbsMonoRet,
}

impl DanfeTax {
    /// Tributo com alíquota percentual.
    pub fn new(
        kind: DanfeTaxKind,
        base: Option<String>,
        rate: Option<String>,
        value: Option<Cents>,
    ) -> Self {
        Self {
            kind,
            base,
            rate,
            per_unit: None,
            value,
        }
    }

    /// Alíquota em reais por unidade de medida.
    pub fn per_unit(mut self, unit: impl Into<String>) -> Self {
        self.per_unit = Some(unit.into());
        self
    }
}

impl DanfeItem {
    /// O tributo com alíquota percentual, que tem lugar próprio nas colunas.
    pub(crate) fn tax(&self, kind: DanfeTaxKind) -> Option<&DanfeTax> {
        let mut taxes = self.taxes.iter();
        taxes.find(|t| t.kind == kind && t.per_unit.is_none())
    }
}

impl DanfeDoc {
    /// Lê uma `<NFe>` ou um `<nfeProc>`, modelo 55 ou 65.
    ///
    /// # Errors
    ///
    /// Devolve [`PdfError::InvalidXml`] se o XML não for de NF-e ou NFC-e.
    pub fn from_xml(xml: &str) -> Result<Self, PdfError> {
        Self::try_from(&parse_nfe_xml(xml)?)
    }

    /// `true` se a nota tem algum tributo da reforma.
    pub fn has_reform_taxes(&self) -> bool {
        self.reform_totals.is_some() || self.items.iter().any(|i| !i.c_class_trib.is_empty())
    }
}

impl TryFrom<&ParsedNFe> for DanfeDoc {
    type Error = PdfError;

    fn try_from(parsed: &ParsedNFe) -> Result<Self, PdfError> {
        let nota = &parsed.invoice;
        let billing = nota.billing.as_ref();
        let installments = billing.and_then(|b| b.installments.as_deref());
        let v_nf = parsed.totals.v_nf.unwrap_or_default();
        let v_nf_tot = nota.v_nf_tot_override.filter(|v| v.0 != 0);
        let items = nota.items.iter().zip(&parsed.item_details);
        Ok(Self {
            access_key: parsed.access_key.clone(),
            series: nota.series,
            number: nota.number,
            inbound: nota.operation_type == Some(0),
            operation_nature: nota.operation_nature.clone(),
            homologation: nota.environment == SefazEnvironment::Homologation,
            landscape: nota.print_format.as_deref() == Some("2"),
            emission_type: nota.emission_type,
            contingency: nota.contingency.as_ref().map(|c| (c.at, c.reason.clone())),
            issued_at: Some(nota.issued_at),
            exit_at: nota.exit_at,
            protocol: parsed.protocol.as_ref().and_then(|p| {
                let mut protocol = DanfeProtocol::new(p.n_prot.clone()?, p.dh_recbto);
                protocol.denied = matches!(&*p.c_stat, "110" | "301" | "302" | "303");
                Some(protocol)
            }),
            cancelled: parsed.cancel_event.is_some(),
            issuer: issuer(&nota.issuer),
            tax_regime: Some(nota.issuer.tax_regime),
            recipient: nota.recipient.as_ref().map(recipient),
            invoice: billing.and_then(|b| b.invoice.as_ref()).map(|f| {
                let discount = f.discount_value.unwrap_or_default();
                format!(
                    "Fatura {}: valor original {}, desconto {}, valor líquido {}",
                    f.number,
                    format::money(f.original_value),
                    format::money(discount),
                    format::money(f.net_value)
                )
            }),
            installments: installments
                .unwrap_or_default()
                .iter()
                .map(|d| DanfeInstallment {
                    number: d.number.clone(),
                    due_date: d.due_date.clone(),
                    value: d.value,
                })
                .collect(),
            totals: parsed.totals.clone(),
            reform_totals: reform_totals(nota)?,
            total: v_nf_tot.unwrap_or(v_nf),
            issqn: nota.issqn_tot.as_ref().map(|t| DanfeIssqn {
                v_serv: t.v_serv,
                v_bc: t.v_bc,
                v_iss: t.v_iss,
            }),
            transport: nota.transport.as_ref().map(transport).unwrap_or_default(),
            items: items.map(|(i, d)| item(i, d)).collect::<Result<_, _>>()?,
            payments: nota.payments.iter().map(payment).collect(),
            change: nota.change_amount,
            additional_info: additional_info(nota, &parsed.totals),
            qr_code: parsed.qr_code.clone(),
            consult_url: parsed.url_chave.clone(),
        })
    }
}

fn text(value: Option<&String>) -> String {
    value.cloned().unwrap_or_default()
}

fn issuer(e: &IssuerData) -> DanfeParty {
    let complement = e.address_complement.as_deref().unwrap_or_default();
    DanfeParty {
        tax_id: e.tax_id.clone(),
        name: e.company_name.clone(),
        state_tax_id: e.state_tax_id.clone(),
        substitute_tax_id: text(e.iest.as_ref()),
        municipal_tax_id: text(e.im.as_ref()),
        address: format::join(&[&e.street, &e.street_number, complement], ", "),
        district: e.district.clone(),
        city: e.city_name.clone(),
        state: e.state_code.clone(),
        zip_code: e.zip_code.clone(),
        phone: text(e.phone.as_ref()),
    }
}

fn recipient(d: &RecipientData) -> DanfeParty {
    let part = |v: &Option<String>| v.clone().unwrap_or_default();
    let address = [&d.street, &d.street_number, &d.complement].map(part);
    DanfeParty {
        tax_id: d.tax_id.clone(),
        name: d.name.clone(),
        state_tax_id: part(&d.state_tax_id),
        substitute_tax_id: String::new(),
        municipal_tax_id: part(&d.im),
        address: format::join(&address.each_ref().map(String::as_str), ", "),
        district: part(&d.district),
        city: part(&d.city_name),
        state: part(&d.state_code),
        zip_code: part(&d.zip_code),
        phone: part(&d.phone),
    }
}

fn transport(t: &TransportData) -> DanfeTransport {
    let weight = |w: Option<f64>| w.map(|w| format::decimal(&format!("{w:.3}"), 3));
    let volume = |v: &fiscal_core::types::VolumeData| DanfeVolume {
        quantity: v.quantity.map(|q| q.to_string()).unwrap_or_default(),
        species: text(v.species.as_ref()),
        brand: text(v.brand.as_ref()),
        number: text(v.number.as_ref()),
        gross_weight: weight(v.gross_weight).unwrap_or_default(),
        net_weight: weight(v.net_weight).unwrap_or_default(),
    };
    let vehicle = t.vehicle.as_ref();
    DanfeTransport {
        freight_mode: t.freight_mode.clone(),
        carrier: t.carrier.as_ref().map(|c| DanfeParty {
            tax_id: text(c.tax_id.as_ref()),
            name: text(c.name.as_ref()),
            state_tax_id: text(c.state_tax_id.as_ref()),
            address: text(c.address.as_ref()),
            city: text(c.municipality.as_ref()),
            state: text(c.state_code.as_ref()),
            ..DanfeParty::default()
        }),
        rntc: text(vehicle.and_then(|v| v.rntc.as_ref())),
        plate: vehicle.map(|v| v.plate.clone()).unwrap_or_default(),
        plate_state: vehicle.map(|v| v.state_code.clone()).unwrap_or_default(),
        volumes: t.volumes.iter().flatten().map(volume).collect(),
    }
}

fn reform_totals(nota: &InvoiceBuildData) -> Result<Option<DanfeReformTotals>, PdfError> {
    if nota.ibs_cbs_tot.is_none() && nota.is_tot.is_none() {
        return Ok(None);
    }
    let of = |field: &str, get: fn(&IbsCbsTotData) -> &Option<String>| {
        let value = nota.ibs_cbs_tot.as_ref().and_then(|t| get(t).as_deref());
        value.map(|v| format::cents(field, v)).transpose()
    };
    Ok(Some(DanfeReformTotals {
        v_cbs: of("vCBS", |t| &t.g_cbs_v_cbs)?,
        v_ibs_uf: of("vIBSUF", |t| &t.g_ibs_uf_v_ibs_uf)?,
        v_ibs_mun: of("vIBSMun", |t| &t.g_ibs_mun_v_ibs_mun)?,
        v_is: nota
            .is_tot
            .as_ref()
            .map(|t| format::cents("vIS", &t.v_is))
            .transpose()?,
        v_ibs_mono: of("vIBSMono", |t| &t.g_mono_v_ibs_mono)?,
        v_cbs_mono: of("vCBSMono", |t| &t.g_mono_v_cbs_mono)?,
        v_ibs_mono_reten: of("vIBSMonoReten", |t| &t.g_mono_v_ibs_mono_reten)?,
        v_cbs_mono_reten: of("vCBSMonoReten", |t| &t.g_mono_v_cbs_mono_reten)?,
    }))
}

fn item(i: &InvoiceItemData, detail: &ParsedItemDetail) -> Result<DanfeItem, PdfError> {
    let mut taxes = icms(i, detail)?;
    if let Some(value) = i.ipi_v_ipi {
        taxes.push(DanfeTax::new(
            DanfeTaxKind::Ipi,
            i.ipi_v_bc.map(plain),
            i.ipi_p_ipi.map(|r| plain(Cents(r.0))),
            Some(value),
        ));
    }
    if let Some(is) = &i.is_data {
        selective_tax(is, detail, &mut taxes)?;
    }
    let reform = i.ibs_cbs.as_ref();
    if let Some(g) = reform.and_then(|r| r.g_ibs_cbs.as_ref()) {
        ibs_cbs(g, &mut taxes)?;
    }
    if let Some(g) = reform.and_then(|r| r.g_ibs_cbs_mono.as_ref()) {
        let unit = i.taxable_unit.as_ref().unwrap_or(&i.unit_of_measure);
        single_phase(g, unit, &mut taxes)?;
    }
    let cst = detail
        .icms_field("CST")
        .or_else(|| detail.icms_field("CSOSN"));
    let origin = detail.icms_field("orig").unwrap_or_default();
    Ok(DanfeItem {
        code: i.product_code.clone(),
        description: i.description.clone(),
        notes: notes(i, &taxes),
        ncm: i.ncm.clone(),
        cst: format!("{origin}{}", cst.unwrap_or_default()),
        cfop: i.cfop.clone(),
        c_class_trib: reform.map(|r| r.c_class_trib.clone()).unwrap_or_default(),
        unit: i.unit_of_measure.clone(),
        quantity: detail.q_com.clone(),
        unit_price: detail.v_un_com.clone(),
        total: i.total_price,
        freight: i.v_frete.unwrap_or_default(),
        insurance: i.v_seg.unwrap_or_default(),
        discount: i.v_desc.unwrap_or_default(),
        other: i.v_outro.unwrap_or_default(),
        out_of_total: i.ind_tot == Some(0),
        taxes,
    })
}

/// Centavos ou centésimos com ponto decimal, como no XML.
fn plain(value: Cents) -> String {
    fiscal_core::format_utils::format_cents_2(value.0)
}

fn icms(i: &InvoiceItemData, detail: &ParsedItemDetail) -> Result<Vec<DanfeTax>, PdfError> {
    let field = |name: &str| detail.icms_field(name).map(str::to_owned);
    let tax = |kind, base, rate, name: &str| -> Result<Option<DanfeTax>, PdfError> {
        let value = detail.icms_field(name);
        let value = value.map(|v| format::cents(name, v)).transpose()?;
        Ok(value.map(|v| DanfeTax::new(kind, field(base), field(rate), Some(v))))
    };
    let unit = i.taxable_unit.as_ref().unwrap_or(&i.unit_of_measure);
    let mono = |kind, base, rate, name: &str| {
        tax(kind, base, rate, name).map(|t| t.map(|t| t.per_unit(unit)))
    };
    use DanfeTaxKind::{Icms, IcmsMono, IcmsMonoRet, IcmsMonoReten, IcmsSt};
    let taxes = [
        tax(Icms, "vBC", "pICMS", "vICMS")?,
        tax(IcmsSt, "vBCST", "pICMSST", "vICMSST")?,
        mono(IcmsMono, "qBCMono", "adRemICMS", "vICMSMono")?,
        mono(
            IcmsMonoReten,
            "qBCMonoReten",
            "adRemICMSReten",
            "vICMSMonoReten",
        )?,
        mono(IcmsMonoRet, "qBCMonoRet", "adRemICMSRet", "vICMSMonoRet")?,
    ];
    Ok(taxes.into_iter().flatten().collect())
}

/// As duas alíquotas do Imposto Seletivo podem vir juntas. O valor é um só, e sai com a
/// percentual se houver.
fn selective_tax(
    is: &IsData,
    detail: &ParsedItemDetail,
    taxes: &mut Vec<DanfeTax>,
) -> Result<(), PdfError> {
    let mut value = Some(format::cents("vIS", &is.v_is)?);
    let specific = is.p_is_espec.as_ref().or(detail.ad_rem_is.as_ref());
    if is.p_is.is_some() || specific.is_none() {
        let (base, rate) = (is.v_bc_is.clone(), is.p_is.clone());
        taxes.push(DanfeTax::new(DanfeTaxKind::Is, base, rate, value.take()));
    }
    if let Some(rate) = specific {
        let unit = is.u_trib.clone().unwrap_or_default();
        let base = is.q_trib.clone();
        let tax = DanfeTax::new(DanfeTaxKind::Is, base, Some(rate.clone()), value);
        taxes.push(tax.per_unit(unit));
    }
    Ok(())
}

/// Com `gRed`, a NT 2026.010 manda imprimir a alíquota efetiva.
fn ibs_cbs(g: &GIbsCbsData, taxes: &mut Vec<DanfeTax>) -> Result<(), PdfError> {
    let (uf, mun, cbs) = (&g.g_ibs_uf, &g.g_ibs_mun, &g.g_cbs);
    use DanfeTaxKind::{Cbs, IbsMun, IbsUf};
    for (kind, rate, reduced, name, value) in [
        (IbsUf, &uf.p_ibs_uf, &uf.g_red, "vIBSUF", &uf.v_ibs_uf),
        (
            IbsMun,
            &mun.p_ibs_mun,
            &mun.g_red,
            "vIBSMun",
            &mun.v_ibs_mun,
        ),
        (Cbs, &cbs.p_cbs, &cbs.g_red, "vCBS", &cbs.v_cbs),
    ] {
        let rate = reduced.as_ref().map_or(rate, |r| &r.p_aliq_efet);
        let value = format::cents(name, value)?;
        let (base, rate) = (Some(g.v_bc.clone()), Some(rate.clone()));
        taxes.push(DanfeTax::new(kind, base, rate, Some(value)));
    }
    Ok(())
}

fn single_phase(
    g: &GIbsCbsMonoData,
    unit: &str,
    taxes: &mut Vec<DanfeTax>,
) -> Result<(), PdfError> {
    use DanfeTaxKind::{CbsMono, CbsMonoRet, CbsMonoReten, IbsMono, IbsMonoRet, IbsMonoReten};
    let mut push = |kind, base: &String, rate: &String, name, value: &str| {
        let value = format::cents(name, value)?;
        let tax = DanfeTax::new(kind, Some(base.clone()), Some(rate.clone()), Some(value));
        taxes.push(tax.per_unit(unit));
        Ok::<(), PdfError>(())
    };
    if let Some(p) = &g.g_mono_padrao {
        push(
            IbsMono,
            &p.q_bc_mono,
            &p.ad_rem_ibs,
            "vIBSMono",
            &p.v_ibs_mono,
        )?;
        push(
            CbsMono,
            &p.q_bc_mono,
            &p.ad_rem_cbs,
            "vCBSMono",
            &p.v_cbs_mono,
        )?;
    }
    if let Some(r) = &g.g_mono_reten {
        let base = &r.q_bc_mono_reten;
        push(
            IbsMonoReten,
            base,
            &r.ad_rem_ibs_reten,
            "vIBSMonoReten",
            &r.v_ibs_mono_reten,
        )?;
        push(
            CbsMonoReten,
            base,
            &r.ad_rem_cbs_reten,
            "vCBSMonoReten",
            &r.v_cbs_mono_reten,
        )?;
    }
    if let Some(r) = &g.g_mono_ret {
        let base = &r.q_bc_mono_ret;
        push(
            IbsMonoRet,
            base,
            &r.ad_rem_ibs_ret,
            "vIBSMonoRet",
            &r.v_ibs_mono_ret,
        )?;
        push(
            CbsMonoRet,
            base,
            &r.ad_rem_cbs_ret,
            "vCBSMonoRet",
            &r.v_cbs_mono_ret,
        )?;
    }
    Ok(())
}

/// Informações do item impressas abaixo da descrição. O Manual pede os lotes, o chassi e
/// a substituição tributária nesse lugar.
fn notes(i: &InvoiceItemData, taxes: &[DanfeTax]) -> Vec<String> {
    let mut notes: Vec<String> = i.inf_ad_prod.iter().cloned().collect();
    for r in i.rastro.iter().flatten() {
        let quantity = format::decimal(&format!("{:.3}", r.q_lote), 0);
        let (made, expires) = (format::iso_date(&r.d_fab), format::iso_date(&r.d_val));
        let lot = &r.n_lote;
        notes.push(format!(
            "Lote {lot}, qtd. {quantity}, fab. {made}, val. {expires}"
        ));
    }
    if let Some(v) = &i.veic_prod {
        notes.push(format!(
            "Chassi {}, motor {}, cor {}",
            v.chassi, v.n_motor, v.x_cor
        ));
    }
    for weapon in i.arma.iter().flatten() {
        notes.push(format!(
            "Arma nº de série {}, cano {}",
            weapon.n_serie, weapon.n_cano
        ));
    }
    if let Some(st) = taxes.iter().find(|t| t.kind == DanfeTaxKind::IcmsSt) {
        let decimal = |v: &Option<String>| format::decimal(v.as_deref().unwrap_or("0"), 2);
        notes.push(format!(
            "ICMS ST: base {}, alíquota {}%, valor {}",
            decimal(&st.base),
            decimal(&st.rate),
            format::money(st.value.unwrap_or_default())
        ));
    }
    notes
}

fn payment(p: &PaymentData) -> DanfePayment {
    let method = match &*p.method {
        "01" => "Dinheiro",
        "02" => "Cheque",
        "03" => "Cartão de crédito",
        "04" => "Cartão de débito",
        "05" => "Cartão da loja",
        "10" => "Vale-alimentação",
        "11" => "Vale-refeição",
        "12" => "Vale-presente",
        "13" => "Vale-combustível",
        "14" => "Duplicata mercantil",
        "15" => "Boleto bancário",
        "16" => "Depósito bancário",
        "17" => "PIX dinâmico",
        "18" => "Transferência ou carteira digital",
        "19" => "Programa de fidelidade",
        "20" => "PIX estático",
        "21" => "Crédito em loja",
        "22" => "Pagamento eletrônico não informado",
        "90" => "Sem pagamento",
        "91" => "Pagamento posterior",
        _ => "Outros",
    };
    DanfePayment {
        method: p.x_pag.clone().unwrap_or_else(|| method.to_owned()),
        value: p.amount,
    }
}

fn additional_info(nota: &InvoiceBuildData, totals: &ParsedTotals) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(info) = &nota.additional_info {
        lines.extend(info.taxpayer_note.clone());
        let observations = info
            .contributor_obs
            .iter()
            .chain(&info.fiscal_obs)
            .flatten();
        lines.extend(observations.map(|o| format!("{}: {}", o.field, o.text)));
        lines.extend(fisco_note(info));
    }
    for reference in nota.references.iter().flatten() {
        lines.push(reference_line(reference));
    }
    let places = [("retirada", &nota.withdrawal), ("entrega", &nota.delivery)];
    for (name, place) in places {
        lines.extend(place.as_ref().map(|p| place_line(name, p)));
    }
    if let Some(taxes) = totals.v_tot_trib.filter(|v| v.0 > 0) {
        let taxes = format::money(taxes);
        lines.push(format!(
            "Valor aproximado dos tributos: R$ {taxes} (Lei 12.741/2012)"
        ));
    }
    lines
}

fn fisco_note(info: &AdditionalInfo) -> Option<String> {
    let note = info.tax_authority_note.as_ref()?;
    Some(format!("Informações de interesse do fisco: {note}"))
}

fn reference_line(reference: &ReferenceDoc) -> String {
    match reference {
        ReferenceDoc::Nfe { access_key } | ReferenceDoc::NfeSig { access_key } => {
            format!("NF-e referenciada: {}", format::access_key(access_key))
        }
        ReferenceDoc::Cte { access_key } => {
            format!("CT-e referenciado: {}", format::access_key(access_key))
        }
        ReferenceDoc::Nf { series, number, .. } => {
            format!("Nota fiscal referenciada: série {series}, nº {number}")
        }
        ReferenceDoc::Nfp { series, number, .. } => {
            format!("Nota de produtor referenciada: série {series}, nº {number}")
        }
        ReferenceDoc::Ecf {
            ecf_number,
            coo_number,
            ..
        } => format!("Cupom fiscal referenciado: ECF {ecf_number}, COO {coo_number}"),
        _ => "Documento referenciado".to_owned(),
    }
}

fn place_line(name: &str, p: &LocationData) -> String {
    let complement = p.complement.as_deref().unwrap_or_default();
    let address = format::join(&[&p.street, &p.number, complement, &p.district], ", ");
    let owner = p.name.as_deref().unwrap_or_default();
    let owner = format::join(&[owner, &format::tax_id(&p.tax_id)], ", ");
    let (city, state) = (&p.city_name, &p.state_code);
    format!("Local de {name}: {owner}, {address}, {city}/{state}")
}
