//! Base explícita do ICMS (`icms_v_bc`), no item e em `ICMSTot`, conferida no XSD.

use super::build_from_data;
use super::det::tests::validate_pl010_lote as conferir;
use crate::newtypes::{Cents, IbgeCode, Rate};
use crate::types::*;

/// Situações tributárias que têm `vBC` no leiaute.
const COM_BASE: &[&str] = &["00", "10", "20", "51", "70", "90", "900"];

/// Item de R$ 100,00 com alíquota de 18%.
fn item(numero: u32, situacao: &str, icms: i64) -> InvoiceItemData {
    let item = InvoiceItemData::new(
        numero,
        "001",
        "Produto",
        "84713012",
        "5102",
        "UN",
        1.0,
        Cents(10_000),
        Cents(10_000),
        situacao,
        Rate(1800),
        Cents(icms),
        "07",
        "07",
    )
    .icms_mod_bc(3);
    match situacao {
        "20" => item.icms_red_bc(Rate(2000)),
        "10" => com_st(item),
        "70" => com_st(item.icms_red_bc(Rate(2000))),
        _ => item,
    }
}

fn com_st(item: InvoiceItemData) -> InvoiceItemData {
    item.icms_mod_bc_st(4)
        .icms_v_bc_st(Cents(12_000))
        .icms_p_icms_st(Rate(1800))
        .icms_v_icms_st(Cents(720))
}

/// Gera a nota e a confere no XSD.
fn gerar(itens: Vec<InvoiceItemData>) -> String {
    let regime = if itens[0].icms_cst.len() == 3 {
        TaxRegime::SimplesNacional
    } else {
        TaxRegime::Normal
    };
    let emitente = IssuerData::new(
        "12345678000199",
        "123456789",
        "Empresa de Teste",
        regime,
        "PR",
        IbgeCode("4106902".into()),
        "Curitiba",
        "Rua Um",
        "1",
        "Centro",
        "80000000",
    );
    let mut nota: InvoiceBuildData = serde_json::from_value(serde_json::json!({
        "schemaVersion": SchemaVersion::PL010,
        "model": InvoiceModel::Nfe,
        "environment": SefazEnvironment::Homologation,
        "issuedAt": "2026-12-01T10:00:00-03:00",
        "issuer": emitente,
        "recipient": RecipientData::new("98765432000198", "Cliente de Teste"),
        "items": itens,
    }))
    .unwrap();
    nota.payments.push(PaymentData::new("01", Cents(10_000)));
    let xml = build_from_data(&nota).unwrap().xml;
    conferir(&xml).unwrap_or_else(|erros| panic!("{erros:?}\n{xml}"));
    xml
}

/// Conteúdo do primeiro `<nome>` do XML.
fn grupo<'a>(xml: &'a str, nome: &str) -> &'a str {
    let (_, resto) = xml.split_once(&format!("<{nome}>")).expect(nome);
    resto.split_once(&format!("</{nome}>")).expect(nome).0
}

#[test]
fn base_informada_sai_no_item_e_no_total() {
    for situacao in COM_BASE {
        let xml = gerar(vec![item(1, situacao, 1440).icms_v_bc(Cents(8_000))]);
        assert_eq!(grupo(grupo(&xml, "ICMS"), "vBC"), "80.00", "{situacao}");
        assert_eq!(grupo(grupo(&xml, "ICMSTot"), "vBC"), "80.00", "{situacao}");
        assert_eq!(
            grupo(grupo(&xml, "ICMSTot"), "vProd"),
            "100.00",
            "{situacao}"
        );
    }
}

#[test]
fn sem_base_informada_vale_o_valor_do_produto() {
    for situacao in COM_BASE {
        let padrao = gerar(vec![item(1, situacao, 1800)]);
        assert_eq!(grupo(grupo(&padrao, "ICMS"), "vBC"), "100.00", "{situacao}");
        assert_eq!(
            grupo(grupo(&padrao, "ICMSTot"), "vBC"),
            "100.00",
            "{situacao}"
        );
        // Informar o próprio valor do produto não muda os itens nem os totais. O
        // começo da nota fica de fora porque o `cNF` é sorteado.
        let igual = gerar(vec![item(1, situacao, 1800).icms_v_bc(Cents(10_000))]);
        let itens_e_totais = |xml: &str| xml.split_once("<det ").unwrap().1.to_owned();
        assert_eq!(
            itens_e_totais(&padrao),
            itens_e_totais(&igual),
            "{situacao}"
        );
    }
}

#[test]
fn total_soma_a_base_de_cada_item() {
    let xml = gerar(vec![
        // Redução de base de 20%.
        item(1, "20", 1440).icms_v_bc(Cents(8_000)),
        // Desconto de R$ 10,00 fora da base.
        item(2, "00", 1620)
            .v_desc(Cents(1_000))
            .icms_v_bc(Cents(9_000)),
        // Frete de R$ 15,00 dentro da base.
        item(3, "00", 2070)
            .v_frete(Cents(1_500))
            .icms_v_bc(Cents(11_500)),
        // Redução com ICMS-ST.
        item(4, "70", 1440).icms_v_bc(Cents(8_000)),
        // Sem base informada: vale o valor do produto.
        item(5, "00", 1800),
        // Isento: não tem `vBC` no leiaute, então a base não entra.
        item(6, "40", 0).icms_v_bc(Cents(7_777)),
    ]);
    let total = grupo(&xml, "ICMSTot");
    // 80,00 + 90,00 + 115,00 + 80,00 + 100,00
    assert_eq!(grupo(total, "vBC"), "465.00");
    assert_eq!(grupo(total, "vICMS"), "83.70");
    assert_eq!(grupo(total, "vProd"), "600.00");
    assert!(!xml.contains("77.77"));
}

#[test]
fn base_zero_nao_volta_para_o_valor_do_produto() {
    let xml = gerar(vec![item(1, "90", 0).icms_v_bc(Cents(0))]);
    assert_eq!(grupo(grupo(&xml, "ICMS"), "vBC"), "0.00");
    assert_eq!(grupo(grupo(&xml, "ICMSTot"), "vBC"), "0.00");
}

#[test]
fn base_no_json_e_opcional() {
    let mut json = serde_json::to_value(item(1, "20", 1440).icms_v_bc(Cents(8_000))).unwrap();
    assert_eq!(json["icmsVBc"], 8_000);
    json.as_object_mut().unwrap().remove("icmsVBc");
    let lido: InvoiceItemData = serde_json::from_value(json).unwrap();
    assert_eq!(lido.icms_v_bc, None);
}
