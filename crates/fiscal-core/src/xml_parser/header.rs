//! Grupos `ide`, `emit`, `dest`, `retirada` e `entrega`.

use super::node::XmlNode;
use crate::FiscalError;
use crate::datetime::FiscalDateTime;
use crate::newtypes::IbgeCode;
use crate::types::{
    ContingencyData, ContingencyType, EmissionType, InvoiceModel, IssuerData, LocationData,
    RecipientData, ReferenceDoc, SefazEnvironment, TaxRegime,
};

pub(super) fn integer(node: &XmlNode, name: &str) -> Result<u32, FiscalError> {
    node.parse_value(name)?.ok_or_else(|| node.missing(name))
}

pub(super) fn datetime(node: &XmlNode, name: &str) -> Result<Option<FiscalDateTime>, FiscalError> {
    node.parse_value(name)
}

/// Lê um campo obrigatório de domínio fechado.
fn domain<T: Copy>(node: &XmlNode, name: &str, values: &[(&str, T)]) -> Result<T, FiscalError> {
    let text = node.required(name)?;
    values
        .iter()
        .find(|(code, _)| *code == text.trim())
        .map(|(_, value)| *value)
        .ok_or_else(|| node.invalid(name, &text))
}

pub(super) fn model(ide: &XmlNode) -> Result<InvoiceModel, FiscalError> {
    let values = [("55", InvoiceModel::Nfe), ("65", InvoiceModel::Nfce)];
    domain(ide, "mod", &values)
}

pub(super) fn environment(ide: &XmlNode) -> Result<SefazEnvironment, FiscalError> {
    let values = [
        ("1", SefazEnvironment::Production),
        ("2", SefazEnvironment::Homologation),
    ];
    domain(ide, "tpAmb", &values)
}

pub(super) fn emission_type(ide: &XmlNode) -> Result<EmissionType, FiscalError> {
    let values = [
        ("1", EmissionType::Normal),
        ("2", EmissionType::FsIa),
        ("4", EmissionType::Epec),
        ("5", EmissionType::FsDa),
        ("6", EmissionType::SvcAn),
        ("7", EmissionType::SvcRs),
        ("9", EmissionType::Offline),
    ];
    domain(ide, "tpEmis", &values)
}

/// Entrada em contingência: `dhCont`, `xJust` e o tipo dado por `tpEmis`.
pub(super) fn contingency(ide: &XmlNode) -> Result<Option<ContingencyData>, FiscalError> {
    let Some(at) = datetime(ide, "dhCont")? else {
        return Ok(None);
    };
    let tp_emis = ide.required("tpEmis")?;
    let contingency_type = tp_emis
        .trim()
        .parse()
        .ok()
        .and_then(ContingencyType::from_tp_emis)
        .ok_or_else(|| ide.invalid("tpEmis", &tp_emis))?;
    Ok(Some(ContingencyData {
        contingency_type,
        reason: ide.required("xJust")?,
        at,
    }))
}

pub(super) fn references(ide: &XmlNode) -> Result<Option<Vec<ReferenceDoc>>, FiscalError> {
    let references = ide
        .children_named("NFref")
        .map(reference)
        .collect::<Result<Vec<_>, _>>()?;
    Ok((!references.is_empty()).then_some(references))
}

fn reference(nfref: &XmlNode) -> Result<ReferenceDoc, FiscalError> {
    let doc = nfref
        .children()
        .first()
        .ok_or_else(|| nfref.missing("refNFe"))?;
    let access_key = doc.text().to_owned();
    Ok(match doc.name() {
        "refNFe" => ReferenceDoc::Nfe { access_key },
        "refNFeSig" => ReferenceDoc::NfeSig { access_key },
        "refCTe" => ReferenceDoc::Cte { access_key },
        "refNF" => ReferenceDoc::Nf {
            state_code: IbgeCode(doc.required("cUF")?),
            year_month: doc.required("AAMM")?,
            tax_id: doc.required("CNPJ")?,
            model: doc.required("mod")?,
            series: doc.required("serie")?,
            number: doc.required("nNF")?,
        },
        "refNFP" => ReferenceDoc::Nfp {
            state_code: IbgeCode(doc.required("cUF")?),
            year_month: doc.required("AAMM")?,
            tax_id: tax_id(doc).ok_or_else(|| doc.missing("CNPJ"))?,
            ie: doc.required("IE")?,
            model: doc.required("mod")?,
            series: doc.required("serie")?,
            number: doc.required("nNF")?,
        },
        "refECF" => ReferenceDoc::Ecf {
            model: doc.required("mod")?,
            ecf_number: doc.required("nECF")?,
            coo_number: doc.required("nCOO")?,
        },
        other => return Err(nfref.invalid(other, &access_key)),
    })
}

/// CNPJ ou CPF, o que houver.
pub(super) fn tax_id(node: &XmlNode) -> Option<String> {
    node.string("CNPJ").or_else(|| node.string("CPF"))
}

/// Documento do grupo `gIdentificacaoAdicional`.
fn additional_id(node: &XmlNode) -> Option<String> {
    let group = node.child("gIdentificacaoAdicional")?;
    group
        .string("CNPJAdicional")
        .or_else(|| group.string("CPFAdicional"))
}

pub(super) fn issuer(emit: &XmlNode) -> Result<IssuerData, FiscalError> {
    let address = emit.required_child("enderEmit")?;
    let regimes = [
        ("1", TaxRegime::SimplesNacional),
        ("2", TaxRegime::SimplesExcess),
        ("3", TaxRegime::Normal),
        ("4", TaxRegime::Mei),
    ];
    Ok(IssuerData {
        tax_id: tax_id(emit).ok_or_else(|| emit.missing("CNPJ"))?,
        state_tax_id: emit.required("IE")?,
        company_name: emit.required("xNome")?,
        trade_name: emit.string("xFant"),
        tax_regime: domain(emit, "CRT", &regimes)?,
        state_code: address.required("UF")?,
        city_code: IbgeCode(address.required("cMun")?),
        city_name: address.required("xMun")?,
        street: address.required("xLgr")?,
        street_number: address.required("nro")?,
        district: address.required("xBairro")?,
        zip_code: address.required("CEP")?,
        address_complement: address.string("xCpl"),
        phone: address.string("fone"),
        iest: emit.string("IEST"),
        im: emit.string("IM"),
        cnae: emit.string("CNAE"),
        tp_regime_ibs_cbs: emit.string("tpRegimeIBSCBS"),
        isuf_emit: emit.string("ISUFEmit"),
        id_adicional: additional_id(emit),
        c_ind_op_cn: emit
            .child("gContranotaPR")
            .and_then(|g| g.string("cIndOpCN")),
    })
}

pub(super) fn recipient(dest: &XmlNode) -> RecipientData {
    let address = |name: &str| dest.child("enderDest").and_then(|a| a.string(name));
    RecipientData {
        tax_id: tax_id(dest)
            .or_else(|| dest.string("idEstrangeiro"))
            .unwrap_or_default(),
        name: dest.string("xNome").unwrap_or_default(),
        state_code: address("UF"),
        state_tax_id: dest.string("IE"),
        street: address("xLgr"),
        street_number: address("nro"),
        district: address("xBairro"),
        city_code: address("cMun").map(IbgeCode),
        city_name: address("xMun"),
        zip_code: address("CEP"),
        complement: address("xCpl"),
        phone: address("fone"),
        email: dest.string("email"),
        isuf: dest.string("ISUF"),
        im: dest.string("IM"),
        ind_ie_dest: dest.string("indIEDest"),
        country_code: address("cPais"),
        country_name: address("xPais"),
        c_cib_obra: dest.string("cCIBObra"),
        id_adicional: additional_id(dest),
    }
}

/// Local de retirada ou de entrega.
pub(super) fn location(node: &XmlNode) -> Result<LocationData, FiscalError> {
    Ok(LocationData {
        tax_id: tax_id(node).ok_or_else(|| node.missing("CNPJ"))?,
        name: node.string("xNome"),
        street: node.required("xLgr")?,
        number: node.required("nro")?,
        complement: node.string("xCpl"),
        district: node.required("xBairro")?,
        city_code: IbgeCode(node.required("cMun")?),
        city_name: node.required("xMun")?,
        state_code: node.required("UF")?,
        zip_code: node.string("CEP"),
        c_pais: node.string("cPais"),
        x_pais: node.string("xPais"),
        fone: node.string("fone"),
        email: node.string("email"),
        ie: node.string("IE"),
    })
}
