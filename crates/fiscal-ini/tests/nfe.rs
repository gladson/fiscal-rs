//! INI -> tipos -> XML do montador oficial -> XSD, para NF-e e NFC-e.
#![cfg(feature = "nfe")]

mod comum;

use comum::validar_nfe;
use fiscal_core::newtypes::Cents;
use fiscal_core::types::{InvoiceModel, SchemaVersion};
use fiscal_ini::{nfe_ini_to_xml, parse_nfe_ini};

const NFE: &str = include_str!("fixtures/nfe.ini");
const NFCE: &str = include_str!("fixtures/nfce.ini");

fn validar(xml: &str) {
    if let Err(erros) = validar_nfe(xml) {
        panic!("{erros:#?}\n{xml}");
    }
}

fn erro(ini: &str) -> String {
    parse_nfe_ini(ini).unwrap_err().to_string()
}

#[test]
fn nfe_completa_vira_xml_valido() {
    let dados = parse_nfe_ini(NFE).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(dados.schema_version, SchemaVersion::PL010);
    assert_eq!((dados.series, dados.number), (1, 4021));
    assert_eq!(dados.issuer.tax_id, "12345678000195");
    assert_eq!(
        dados.issuer.trade_name.as_deref(),
        Some("Horizonte; Metais")
    );
    assert_eq!(dados.items.len(), 2);
    assert_eq!(dados.items[0].unit_price, Cents(10_050));
    assert_eq!(
        dados.items[0].description,
        "Vergalhao de aco 10 mm = barra 12 m"
    );
    assert_eq!(dados.items[1].quantity, 2.5);
    let parcelas = dados.billing.unwrap().installments.unwrap();
    assert_eq!(parcelas[1].due_date, "2027-05-10");

    let gerado = nfe_ini_to_xml(NFE).unwrap();
    validar(&gerado.xml);
    assert_eq!(gerado.access_key.len(), 44);
    assert!(
        gerado
            .xml
            .contains("<dhEmi>2027-03-10T09:15:00-03:00</dhEmi>")
    );
    assert!(
        gerado
            .xml
            .contains("<xNome>Construtora Aurora &amp; Filhos</xNome>")
    );
}

#[test]
fn nfce_vira_xml_valido() {
    let dados = parse_nfe_ini(NFCE).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(dados.model, InvoiceModel::Nfce);
    assert_eq!(dados.schema_version, SchemaVersion::PL009);
    assert_eq!(dados.change_amount, Some(Cents(70)));
    let cartoes = dados.payment_card_details.unwrap();
    assert_eq!(cartoes[0].integ_type, None);
    assert_eq!(cartoes[1].integ_type.as_deref(), Some("2"));
    validar(&nfe_ini_to_xml(NFCE).unwrap().xml);
}

#[test]
fn aceita_crlf_e_bom() {
    let ini = format!("\u{feff}{}", NFE.replace('\n', "\r\n"));
    validar(&nfe_ini_to_xml(&ini).unwrap().xml);
}

/// Troca uma linha do arquivo e devolve o número dela junto.
fn trocar(ini: &str, secao: &str, de: &str, para: &str) -> (String, usize) {
    let mut na_secao = false;
    let mut linha = 0;
    let saida: Vec<&str> = ini
        .lines()
        .enumerate()
        .map(|(i, l)| {
            if l.starts_with('[') {
                na_secao = l == format!("[{secao}]");
            }
            if na_secao && l == de && linha == 0 {
                linha = i + 1;
                para
            } else {
                l
            }
        })
        .collect();
    assert_ne!(linha, 0, "[{secao}] {de} não está no arquivo de teste");
    (saida.join("\n"), linha)
}

#[test]
fn erro_aponta_secao_chave_e_linha() {
    let casos = [
        (
            "Produto002",
            "vProd=50,00",
            "vProd=cinquenta",
            "vProd",
            "valor decimal inválido",
        ),
        (
            "Produto001",
            "vUnCom=100,50",
            "vUnCom=100,505",
            "vUnCom",
            "o tipo público do valor unitário guarda centavos: no máximo 2 casas",
        ),
        (
            "Produto001",
            "vProd=1005,00",
            "vProd=1.005,00",
            "vProd",
            "valor decimal inválido: use um só separador, sem milhar",
        ),
        (
            "Duplicata001",
            "dVenc=10/04/2027",
            "dVenc=31/04/2027",
            "dVenc",
            "data inválida: use DD/MM/AAAA ou AAAA-MM-DD",
        ),
        (
            "ICMS002",
            "vBC=50",
            "vBC=45",
            "vBC",
            "o montador oficial gera \"50.00\" neste campo",
        ),
        (
            "Total",
            "vNF=1202,61",
            "vNF=1202,60",
            "vNF",
            "o montador oficial gera \"1202.61\" neste campo",
        ),
        (
            "PIS002",
            "CST=07",
            "CST=07\nvPIS=1,00",
            "",
            "o montador oficial não leva este campo ao XML nesta combinação de dados",
        ),
        (
            "Identificacao",
            "natOp=Venda de mercadoria",
            "cNF=12345678",
            "cNF",
            "o montador oficial gera o código numérico e o dígito da chave de acesso; deixe este campo vazio",
        ),
        (
            "Emitente",
            "IM=998877",
            "InscMun=998877",
            "InscMun",
            "chave não reconhecida ou sem suporte nesta seção",
        ),
        (
            "Emitente",
            "CNPJCPF=12.345.678/0001-95",
            "CNPJCPF=123",
            "CNPJCPF",
            "CPF ou CNPJ inválido",
        ),
        (
            "Destinatario",
            "CEP=13010-000",
            "CEP=",
            "CEP",
            "chave obrigatória ausente ou vazia",
        ),
        (
            "Destinatario",
            "CNPJCPF=98.765.432/0001-98",
            "CNPJCPF=12ABC34501DE35",
            "CNPJCPF",
            "o montador oficial não leva este campo ao XML nesta combinação de dados",
        ),
    ];
    for (secao, de, para, chave, motivo) in casos {
        let (ini, linha) = trocar(NFE, secao, de, para);
        let (chave, linha) = if chave.is_empty() {
            ("vPIS", linha + 1)
        } else {
            (chave, linha)
        };
        assert_eq!(
            erro(&ini),
            format!("[{secao}].{chave} (linha {linha}): {motivo}")
        );
    }
}

#[test]
fn erro_de_secao_ausente_ou_sobrando() {
    assert_eq!(erro(""), "[Identificacao]: seção obrigatória ausente");
    let sem_pagamento = NFE.replace("[pag001]", "[pagamento]");
    assert!(erro(&sem_pagamento).starts_with("[pag001]: a nota precisa"));
    let sobra = format!("{NFE}\n[Produto2001x]\ncProd=1\n");
    assert!(erro(&sobra).contains("seção não reconhecida"));
    // Tributo de um produto que não existe não pode sumir.
    let orfao = format!("{NFE}\n[ICMS003]\nCST=00\n");
    let linha = NFE.lines().count() + 2;
    assert_eq!(
        erro(&orfao),
        format!(
            "[ICMS003] (linha {linha}): seção não reconhecida, ou sem a seção principal a que pertence"
        )
    );
}
