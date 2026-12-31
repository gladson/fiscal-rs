//! Leitura de NF-e e NFC-e já emitidas para os tipos usados na emissão.
//!
//! [`parse_nfe_xml`] recebe uma `<NFe>` ou um `<nfeProc>` e devolve um [`ParsedNFe`], com a nota
//! em [`InvoiceBuildData`], o protocolo, o cancelamento e o QR Code. [`XmlNode`] é a árvore XML
//! que serve de base e pode ser usada para ler outros documentos.
//!
//! ```
//! # fn exemplo(xml: &str) -> Result<(), fiscal_core::FiscalError> {
//! use fiscal_core::xml_parser::parse_nfe_xml;
//!
//! let nota = parse_nfe_xml(xml)?;
//! println!("{}: {} itens", nota.access_key, nota.invoice.items.len());
//! if let Some(protocolo) = &nota.protocol {
//!     println!("{} {}", protocolo.c_stat, protocolo.x_motivo);
//! }
//! # Ok(())
//! # }
//! ```
//!
//! # Limites do modelo de emissão
//!
//! `InvoiceBuildData` foi feito para emitir e guarda menos do que um XML pode trazer. O que não
//! cabe nele fica em [`ParsedNFe::totals`] e [`ParsedNFe::item_details`], com o texto do XML:
//!
//! - a base do ICMS próprio, que na emissão é sempre o valor do produto;
//! - os campos do ICMS sem par em `InvoiceItemData`, como `pDif` e `vBCSTRet`;
//! - `vUnCom` e `vUnTrib` com mais de duas casas, arredondados em `InvoiceItemData`.
//!
//! O `cNF` também não cabe: a emissão sorteia outro, e a chave de acesso muda.
//!
//! Por isso gerar o XML de novo a partir de uma nota de outro emissor pode dar um documento
//! diferente. Para reimprimir ou guardar a nota, use sempre o XML original.

mod decimal;
mod header;
mod item;
mod node;
mod optional;
mod parsed;
mod reforma;

#[cfg(test)]
mod tests;

pub use node::XmlNode;
pub use parsed::{
    ParsedEvent, ParsedItemDetail, ParsedNFe, ParsedProtocol, ParsedTotals, XmlField,
};

use crate::FiscalError;
use crate::types::{InvoiceBuildData, SchemaVersion};

/// Grupos e campos que só existem a partir do leiaute PL_010.
const PL010_TAGS: [&str; 25] = [
    "IBSCBS",
    "IS",
    "IBSCBSTot",
    "ISTot",
    "vNFTot",
    "vItem",
    "gCompraGov",
    "gPagAntecipado",
    "gPgtoVinc",
    "tpNFDebito",
    "tpNFCredito",
    "cIndOp",
    "tpRegimeIBSCBS",
    "ISUFEmit",
    "gIdentificacaoAdicional",
    "gContranotaPR",
    "cCIBObra",
    "tpCredPresIBSZFM",
    "nDPI",
    "vUnComLiq",
    "vProdLiqTot",
    "cAtivSN",
    "identProd",
    "ICMSPrevistoPagtoAntecip",
    "agropecuario",
];

/// Lê uma NF-e (modelo 55) ou NFC-e (modelo 65).
///
/// Aceita `<NFe>` ou `<nfeProc>`, com ou sem declaração XML e prefixo de namespace. No
/// `<nfeProc>`, lê também o `<protNFe>` e, se houver, o evento de cancelamento anexado.
///
/// A função **não** valida contra o XSD, não confere a assinatura e não recalcula tributos.
///
/// # Errors
///
/// - [`FiscalError::WrongDocument`] se a raiz não for `<NFe>` nem `<nfeProc>`;
/// - [`FiscalError::MissingRequiredField`] se faltar um campo obrigatório do leiaute;
/// - [`FiscalError::XmlParsing`] se o XML for malformado ou um valor não couber no seu tipo.
pub fn parse_nfe_xml(xml: &str) -> Result<ParsedNFe, FiscalError> {
    let root = XmlNode::parse(xml)?;
    let nfe = match root.name() {
        "NFe" => &root,
        "nfeProc" => root.required_child("NFe")?,
        other => {
            return Err(FiscalError::WrongDocument(format!(
                "esperado <NFe> ou <nfeProc>, veio <{other}>"
            )));
        }
    };
    let inf = nfe.required_child("infNFe")?;
    let access_key = access_key(inf)?;
    let supl = nfe.child("infNFeSupl");
    let digest = ["Signature", "SignedInfo", "Reference", "DigestValue"];

    Ok(ParsedNFe {
        invoice: parse_invoice(inf)?,
        access_key,
        signature_digest: nfe.path(&digest).map(|n| parsed::compact(n.text())),
        qr_code: supl.and_then(|s| s.value("qrCode")).map(trimmed),
        url_chave: supl.and_then(|s| s.value("urlChave")).map(trimmed),
        protocol: root
            .path(&["protNFe", "infProt"])
            .map(ParsedProtocol::from_inf_prot)
            .transpose()?,
        cancel_event: parsed::cancel_event(&root)?,
        version: inf.attr("versao").unwrap_or_default().to_owned(),
        c_mun_fg: inf.required_child("ide")?.required("cMunFG")?,
        hash_csrt: inf
            .path(&["infRespTec", "hashCSRT"])
            .map(|n| trimmed(n.text())),
        totals: ParsedTotals::read(inf)?,
        item_details: inf
            .children_named("det")
            .map(ParsedItemDetail::read)
            .collect::<Result<_, _>>()?,
    })
}

fn trimmed(text: &str) -> String {
    text.trim().to_owned()
}

/// Tira a chave de `infNFe/@Id`, que é `NFe` seguido das 44 posições.
fn access_key(inf: &XmlNode) -> Result<String, FiscalError> {
    let id = inf.attr("Id").ok_or_else(|| inf.missing("@Id"))?;
    id.strip_prefix("NFe")
        .filter(|key| key.len() == 44 && key.bytes().all(|b| b.is_ascii_alphanumeric()))
        .map(str::to_owned)
        .ok_or_else(|| inf.invalid("@Id", id))
}

fn parse_invoice(inf: &XmlNode) -> Result<InvoiceBuildData, FiscalError> {
    let ide = inf.required_child("ide")?;
    let total = inf.required_child("total")?;
    let pag = inf.child("pag");
    let contingency = header::contingency(ide)?;
    let (payments, payment_card_details) = optional::payments(pag)?;
    let pl010 = PL010_TAGS.iter().any(|tag| inf.find(tag).is_some());

    Ok(InvoiceBuildData {
        schema_version: if pl010 {
            SchemaVersion::PL010
        } else {
            SchemaVersion::PL009
        },
        model: header::model(ide)?,
        series: header::integer(ide, "serie")?,
        number: header::integer(ide, "nNF")?,
        emission_type: header::emission_type(ide)?,
        environment: header::environment(ide)?,
        issued_at: header::datetime(ide, "dhEmi")?.ok_or_else(|| ide.missing("dhEmi"))?,
        operation_nature: ide.required("natOp")?,
        issuer: header::issuer(inf.required_child("emit")?)?,
        recipient: inf.child("dest").map(header::recipient),
        items: inf
            .children_named("det")
            .map(item::parse_item)
            .collect::<Result<_, _>>()?,
        payments,
        change_amount: pag.map(|p| p.cents("vTroco")).transpose()?.flatten(),
        payment_card_details,
        exit_at: header::datetime(ide, "dhSaiEnt")?,
        operation_type: ide.parse_value("tpNF")?,
        purpose_code: ide.parse_value("finNFe")?,
        destination_indicator: ide.string("idDest"),
        intermediary_indicator: ide.string("indIntermed"),
        emission_process: ide.string("procEmi"),
        consumer_type: ide.string("indFinal"),
        buyer_presence: ide.string("indPres"),
        print_format: ide.string("tpImp"),
        ver_proc: ide.string("verProc"),
        references: header::references(ide)?,
        transport: inf.child("transp").map(optional::transport).transpose()?,
        billing: inf.child("cobr").map(optional::billing).transpose()?,
        withdrawal: inf.child("retirada").map(header::location).transpose()?,
        delivery: inf.child("entrega").map(header::location).transpose()?,
        authorized_xml: optional::authorized(inf),
        additional_info: inf
            .child("infAdic")
            .map(|n| optional::additional_info(n, contingency.as_ref()))
            .transpose()?
            .flatten(),
        contingency,
        intermediary: inf
            .child("infIntermed")
            .map(optional::intermediary)
            .transpose()?,
        ret_trib: total.child("retTrib").map(optional::ret_trib).transpose()?,
        tech_responsible: inf
            .child("infRespTec")
            .map(optional::tech_responsible)
            .transpose()?,
        purchase: inf.child("compra").map(optional::purchase),
        export: inf.child("exporta").map(optional::export).transpose()?,
        issqn_tot: total
            .child("ISSQNtot")
            .map(optional::issqn_tot)
            .transpose()?,
        cana: inf.child("cana").map(optional::cana).transpose()?,
        agropecuario: inf
            .child("agropecuario")
            .map(optional::agropecuario)
            .transpose()?,
        compra_gov: ide
            .child("gCompraGov")
            .map(reforma::compra_gov)
            .transpose()?,
        pag_antecipado: ide
            .child("gPagAntecipado")
            .map(reforma::pag_antecipado_nota),
        tp_nf_debito: ide.string("tpNFDebito"),
        tp_nf_credito: ide.string("tpNFCredito"),
        c_ind_op: ide.string("cIndOp"),
        pgto_vinc: reforma::pgto_vinc(inf)?,
        is_tot: total.child("ISTot").map(reforma::is_tot).transpose()?,
        ibs_cbs_tot: total.child("IBSCBSTot").map(reforma::ibs_cbs_tot),
        v_nf_tot_override: reforma::v_nf_tot(total)?,
        only_ascii: false,
        calculation_method: Default::default(),
        faturamento_direto_sem_st: false,
    })
}
