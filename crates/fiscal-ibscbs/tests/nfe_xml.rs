//! Conferência da NF-e e da NFC-e a partir do XML emitido.

mod comum;

use comum::{nota, produto};
use fiscal_core::newtypes::{Cents, Rate4};
use fiscal_core::tax_ibs_cbs::IbsCbsData;
use fiscal_core::types::{CalculationMethod, InvoiceBuildData, SchemaVersion};
use fiscal_ibscbs::adaptadores::nfe;
use fiscal_ibscbs::{
    Aliquotas, Erro, Item, conferir_campos_nfe, conferir_nfe, conferir_nfe_xml,
    conferir_valor_total_nfe, totalizar,
};

/// Nota de 2027 com dois itens de R$ 1.000,00 na alíquota padrão.
fn nota_de_2027() -> InvoiceBuildData {
    let mut nota = nota("2027-03-01");
    nota.calculation_method = CalculationMethod::RtcByDate;
    let aliquotas = Aliquotas::vigentes("2027-03-01".parse().unwrap()).unwrap();
    let calculados = vec![Item::new(Cents(100_000), aliquotas).calcular().unwrap(); 2];
    for (numero, calculado) in (1..).zip(&calculados) {
        let ibs_cbs = IbsCbsData::new("000", "000001").g_ibs_cbs(nfe::grupo(calculado));
        nota.items.push(produto(numero, ibs_cbs));
    }
    nota.ibs_cbs_tot = Some(nfe::total(&totalizar(&calculados).unwrap()));
    nota
}

fn xml(nota: &InvoiceBuildData) -> String {
    fiscal_core::xml_builder::build_from_data(nota).unwrap().xml
}

/// Troca a primeira ocorrência, que precisa existir.
fn trocar(xml: &str, de: &str, para: &str) -> String {
    assert!(xml.contains(de), "falta {de} em {xml}");
    xml.replacen(de, para, 1)
}

/// `(item, regra)` de cada divergência.
fn regras(xml: &str) -> Vec<(Option<u32>, &'static str)> {
    let divergencias = conferir_nfe_xml(xml).unwrap();
    divergencias.iter().map(|d| (d.item, d.regra)).collect()
}

#[test]
fn nota_correta_nao_tem_divergencia() {
    let xml = xml(&nota_de_2027());
    assert!(xml.contains("<vItem>") && xml.contains("<vNFTot>"));
    assert_eq!(regras(&xml), []);
    let proc = format!(
        r#"<?xml version="1.0"?><nfeProc xmlns="http://www.portalfiscal.inf.br/nfe" versao="4.00">{xml}</nfeProc>"#
    );
    assert_eq!(regras(&proc), []);
}

/// A `<NFe>` e o `<nfeProc>` usados aqui valem nos schemas oficiais, com assinatura de
/// mentira: o XSD só confere o formato dela.
#[test]
fn xml_da_conferencia_vale_no_xsd() {
    let nfe = xml(&nota_de_2027());
    let chave = &fiscal_core::xml_parser::parse_nfe_xml(&nfe)
        .unwrap()
        .access_key;
    let assinatura = format!(
        r##"<Signature xmlns="http://www.w3.org/2000/09/xmldsig#"><SignedInfo><CanonicalizationMethod Algorithm="http://www.w3.org/TR/2001/REC-xml-c14n-20010315"/><SignatureMethod Algorithm="http://www.w3.org/2000/09/xmldsig#rsa-sha1"/><Reference URI="#NFe{chave}"><Transforms><Transform Algorithm="http://www.w3.org/2000/09/xmldsig#enveloped-signature"/><Transform Algorithm="http://www.w3.org/TR/2001/REC-xml-c14n-20010315"/></Transforms><DigestMethod Algorithm="http://www.w3.org/2000/09/xmldsig#sha1"/><DigestValue>AAAAAAAAAAAAAAAAAAAAAAAAAAA=</DigestValue></Reference></SignedInfo><SignatureValue>AAAA</SignatureValue><KeyInfo><X509Data><X509Certificate>AAAA</X509Certificate></X509Data></KeyInfo></Signature></NFe>"##
    );
    let assinada = trocar(&nfe, "</NFe>", &assinatura);
    assert_eq!(fiscal_xsd::schemas::nfe().validate(&assinada), Ok(()));
    assert!(fiscal_xsd::schemas::nfe().validate(&nfe).is_err());

    let proc = format!(
        r#"<nfeProc xmlns="http://www.portalfiscal.inf.br/nfe" versao="4.00">{assinada}<protNFe versao="4.00"><infProt><tpAmb>1</tpAmb><verAplic>AM4.00</verAplic><chNFe>{chave}</chNFe><dhRecbto>2027-03-01T10:00:01-03:00</dhRecbto><nProt>113270000000001</nProt><digVal>AAAAAAAAAAAAAAAAAAAAAAAAAAA=</digVal><cStat>100</cStat><xMotivo>Autorizado o uso da NF-e</xMotivo></infProt></protNFe></nfeProc>"#
    );
    assert_eq!(fiscal_xsd::schemas::nfe_proc().validate(&proc), Ok(()));
    assert_eq!(regras(&proc), []);
}

/// O XML dá o mesmo resultado que os dados de onde ele saiu.
#[test]
fn aponta_o_mesmo_que_a_conferencia_dos_dados() {
    let mut nota = nota_de_2027();
    let grupo = nota.items[1].ibs_cbs.as_mut().unwrap();
    grupo.g_ibs_cbs.as_mut().unwrap().g_cbs.v_cbs = "1.00".into();
    nota.items[0].v_item = Some(Cents(1));

    let mut esperado = conferir_nfe(&nota).unwrap();
    esperado.extend(conferir_campos_nfe(&nota).unwrap());
    esperado.extend(conferir_valor_total_nfe(&nota).unwrap());
    let encontrado = conferir_nfe_xml(&xml(&nota)).unwrap();
    assert_eq!(encontrado, esperado);
    let itens: Vec<_> = encontrado.iter().map(|d| (d.item, d.regra)).collect();
    assert!(itens.contains(&(Some(2), "UB67-10")), "{itens:?}");
    assert!(itens.contains(&(Some(1), "VB01-10")), "{itens:?}");
}

/// O total conferido é o do XML, e não o que o `fiscal-core` calcularia.
#[test]
fn aponta_total_alterado_no_xml() {
    let xml = xml(&nota_de_2027());
    let inicio = xml.find("<vNFTot>").unwrap();
    let fim = xml.find("</vNFTot>").unwrap();
    let alterado = trocar(&xml, &xml[inicio..fim], "<vNFTot>9999.99");
    assert_eq!(regras(&alterado), [(None, "W60-10")]);
}

/// `vItem` é opcional: a falta dele não é divergência e impede somar o `vNFTot`.
#[test]
fn item_sem_v_item_nao_e_conferido() {
    let xml = xml(&nota_de_2027());
    let inicio = xml.find("<vItem>").unwrap();
    let fim = xml.find("</vItem>").unwrap() + "</vItem>".len();
    let sem_o_primeiro = trocar(&xml, &xml[inicio..fim], "");
    assert_eq!(regras(&sem_o_primeiro), []);
    // O segundo item, que tem o campo, continua conferido.
    let alterado = trocar(&sem_o_primeiro, "<vItem>", "<vItem>1");
    assert_eq!(regras(&alterado), [(Some(2), "VB01-10")]);
}

#[test]
fn recusa_o_que_nao_da_para_conferir() {
    for texto in ["", "<NFe>", "<CTe/>", "<NFe><infNFe/></NFe>"] {
        let erro = conferir_nfe_xml(texto).unwrap_err();
        assert!(matches!(erro, Erro::XmlNfeInvalido(_)), "{texto}: {erro}");
    }
    let mut antiga = nota_de_2027();
    antiga.schema_version = SchemaVersion::PL009;
    antiga.ibs_cbs_tot = None;
    antiga.items.iter_mut().for_each(|i| i.ibs_cbs = None);
    let erro = conferir_nfe_xml(&xml(&antiga)).unwrap_err();
    assert_eq!(erro, Erro::LeiauteSemIbsCbs);

    // Data que ainda não tem alíquota publicada.
    let futura = trocar(&xml(&nota_de_2027()), "<dhEmi>2027-", "<dhEmi>2040-");
    assert!(conferir_nfe_xml(&futura).is_err());
}

/// Percentual com quatro casas chega inteiro, sem passar por ponto flutuante.
#[test]
fn percentuais_do_xml_sao_exatos() {
    let xml = xml(&nota_de_2027());
    let lida = fiscal_core::xml_parser::parse_nfe_xml(&xml).unwrap();
    let grupo = lida.invoice.items[0].ibs_cbs.as_ref().unwrap();
    let p_cbs = &grupo.g_ibs_cbs.as_ref().unwrap().g_cbs.p_cbs;
    let esperado = Aliquotas::vigentes("2027-03-01".parse().unwrap()).unwrap();
    assert_eq!(p_cbs.replace('.', "").parse(), Ok(esperado.cbs.0));
    assert_ne!(esperado.cbs, Rate4(0));
}
