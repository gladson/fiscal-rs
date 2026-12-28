//! Nota e item de teste.

use fiscal_core::newtypes::{Cents, IbgeCode, Rate};
use fiscal_core::tax_ibs_cbs::IbsCbsData;
use fiscal_core::types::*;

/// Nota do regime normal, sem itens, em produção.
pub fn nota(data: &str) -> InvoiceBuildData {
    let emitente = IssuerData::new(
        "12345678000199",
        "123456789",
        "Empresa de Teste",
        TaxRegime::Normal,
        "AM",
        IbgeCode("1302603".into()),
        "Manaus",
        "Rua Um",
        "1",
        "Centro",
        "69000000",
    );
    let mut nota: InvoiceBuildData = serde_json::from_value(serde_json::json!({
        "schemaVersion": SchemaVersion::PL010,
        "model": InvoiceModel::Nfe,
        "environment": SefazEnvironment::Production,
        "issuedAt": format!("{data}T10:00:00-03:00"),
        "issuer": emitente,
    }))
    .unwrap();
    let mut destino = RecipientData::new("98765432000198", "Cliente de Teste")
        .state_code("AM")
        .city_code(IbgeCode("1302603".into()));
    destino.city_name = Some("Manaus".into());
    destino.street = Some("Rua Dois".into());
    destino.street_number = Some("2".into());
    destino.district = Some("Centro".into());
    destino.zip_code = Some("69000000".into());
    nota.recipient = Some(destino);
    nota.payments.push(PaymentData::new("01", Cents(100_000)));
    nota
}

/// Item de R$ 1.000,00 com ICMS, PIS e COFINS sem valor.
pub fn produto(numero: u32, ibs_cbs: IbsCbsData) -> InvoiceItemData {
    InvoiceItemData::new(
        numero,
        "001",
        "Produto",
        "84713012",
        "5102",
        "UN",
        1.0,
        Cents(100_000),
        Cents(100_000),
        "41",
        Rate(0),
        Cents(0),
        "07",
        "07",
    )
    .ibs_cbs(ibs_cbs)
}
