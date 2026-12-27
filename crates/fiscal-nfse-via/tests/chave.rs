//! Chave de acesso e identificadores. Todos os dados são sintéticos; os
//! dígitos verificadores esperados foram calculados fora deste crate, pela
//! regra do Anexo IV v1.00.05.

use fiscal_nfse_via::{AnoMes, ChaveAcesso, Cnpj, ComponentesChave, TipoEvento};

const NUMERICA: &str = "00001001112223330001810000000000001001261212345671";
const ALFANUMERICA: &str = "0000100112ABC34501DE350000000000042A01261276543210";

fn componentes() -> ComponentesChave {
    ComponentesChave {
        trecho: "0000100".into(),
        amb_ger: 1,
        cnpj: "11222333000181".parse().unwrap(),
        numero: 1,
        serie: "001".into(),
        ano_mes: AnoMes::new(2026, 12).unwrap(),
        codigo_numerico: 1_234_567,
    }
}

fn erro(c: &ComponentesChave) -> String {
    c.gerar().unwrap_err().to_string()
}

/// Troca um caractere da chave numérica.
fn trocar(posicao: usize, por: &str) -> String {
    let mut s = NUMERICA.to_owned();
    s.replace_range(posicao..posicao + por.len(), por);
    s
}

#[test]
fn gera_chave_numerica() {
    assert_eq!(componentes().gerar().unwrap().as_str(), NUMERICA);
}

#[test]
fn gera_chave_com_cnpj_e_serie_alfanumericos() {
    let c = ComponentesChave {
        cnpj: "12ABC34501DE35".parse().unwrap(),
        numero: 42,
        serie: "A01".into(),
        codigo_numerico: 7_654_321,
        ..componentes()
    };
    assert_eq!(c.gerar().unwrap().as_str(), ALFANUMERICA);
}

#[test]
fn separa_as_partes_da_chave() {
    let c: ChaveAcesso = ALFANUMERICA.parse().unwrap();
    assert_eq!(c.trecho(), "0000100");
    assert_eq!(c.amb_ger(), "1");
    assert_eq!(c.cnpj(), "12ABC34501DE35");
    assert_eq!(c.numero(), "0000000000042");
    assert_eq!(c.serie(), "A01");
    assert_eq!(c.ano_mes(), "2612");
    assert_eq!(c.codigo_numerico(), "7654321");
    assert_eq!(c.digito_verificador(), "0");
}

#[test]
fn aceita_os_limites_de_cada_parte() {
    let c = ComponentesChave {
        amb_ger: 9,
        numero: 9_999_999_999_999,
        codigo_numerico: 0,
        ano_mes: AnoMes::new(2099, 1).unwrap(),
        ..componentes()
    }
    .gerar()
    .unwrap();
    assert_eq!(c.numero(), "9999999999999");
    assert_eq!(c.codigo_numerico(), "0000000");
    assert_eq!(c.ano_mes(), "9901");
    assert_eq!(c.as_str().parse::<ChaveAcesso>().unwrap(), c);
}

#[test]
fn recusa_componentes_fora_do_formato() {
    let casos = [
        (
            "trecho",
            ComponentesChave {
                trecho: "100".into(),
                ..componentes()
            },
        ),
        (
            "trecho",
            ComponentesChave {
                trecho: "000010A".into(),
                ..componentes()
            },
        ),
        (
            "ambiente gerador",
            ComponentesChave {
                amb_ger: 10,
                ..componentes()
            },
        ),
        (
            "nNFSeVia",
            ComponentesChave {
                numero: 10_000_000_000_000,
                ..componentes()
            },
        ),
        (
            "serie",
            ComponentesChave {
                serie: "1".into(),
                ..componentes()
            },
        ),
        (
            "serie",
            ComponentesChave {
                serie: "a01".into(),
                ..componentes()
            },
        ),
        (
            "serie",
            ComponentesChave {
                serie: "é1".into(),
                ..componentes()
            },
        ),
        (
            "código numérico",
            ComponentesChave {
                codigo_numerico: 10_000_000,
                ..componentes()
            },
        ),
    ];
    for (campo, c) in casos {
        assert!(erro(&c).contains(campo), "{campo}: {}", erro(&c));
    }
}

#[test]
fn recusa_ano_e_mes_fora_do_leiaute() {
    for (ano, mes) in [(1999, 1), (2100, 1), (2026, 0), (2026, 13)] {
        assert!(AnoMes::new(ano, mes).is_err(), "{ano}-{mes}");
    }
}

#[test]
fn recusa_chave_invalida() {
    let casos = [
        ("vazia", String::new(), "50 posições"),
        ("curta", NUMERICA[..49].to_owned(), "50 posições"),
        ("longa", format!("{NUMERICA}0"), "50 posições"),
        ("letra no trecho", trocar(0, "A"), "50 posições"),
        ("minúscula no CNPJ", trocar(8, "a"), "50 posições"),
        ("multibyte", format!("é{}", &NUMERICA[2..]), "50 posições"),
        ("CNPJ", trocar(8, "2"), "CNPJ inválido"),
        ("mês", trocar(40, "13"), "mês"),
        ("dígito", trocar(49, "2"), "dígito verificador"),
        ("número adulterado", trocar(34, "2"), "dígito verificador"),
    ];
    for (nome, chave, motivo) in casos {
        let e = chave.parse::<ChaveAcesso>().unwrap_err().to_string();
        assert!(e.contains(motivo), "{nome}: {e}");
    }
}

#[test]
fn identificadores_seguem_o_leiaute() {
    let c = componentes().gerar().unwrap();
    assert_eq!(c.id_nfse_via(), format!("VIA{NUMERICA}"));
    assert_eq!(c.id_nfse_via().len(), 53);
    for (tipo, codigo) in [
        (TipoEvento::Cancelamento, "101101"),
        (TipoEvento::CancelamentoPorSubstituicao, "105102"),
        (TipoEvento::ManifestacaoAceite, "203202"),
        (TipoEvento::ManifestacaoRejeicao, "203204"),
    ] {
        let id = c.id_evento(tipo, 1).unwrap();
        assert_eq!(id, format!("EVT{NUMERICA}{codigo}001"));
        assert_eq!(id.len(), 62);
    }
    assert!(c.id_evento(TipoEvento::Cancelamento, 0).is_err());
    assert!(c.id_evento(TipoEvento::Cancelamento, 1000).is_err());
}

#[test]
fn cnpj_aceita_numerico_e_alfanumerico() {
    for v in ["11222333000181", "06157250000116", "12ABC34501DE35"] {
        assert_eq!(v.parse::<Cnpj>().unwrap().as_str(), v);
    }
}

#[test]
fn cnpj_recusa_formato_e_digito_errados() {
    for v in [
        "",
        "1122233300018",
        "11.222.333/0001-81",
        "11222333000180",
        "11222333000191",
        "12abc34501de35",
        "12ABC34501DEA5",
        "00000000000000",
        "é2ABC34501DE3",
    ] {
        assert!(v.parse::<Cnpj>().is_err(), "{v}");
    }
}

#[test]
fn json_valida_na_leitura() {
    let c = componentes().gerar().unwrap();
    let json = serde_json::to_string(&c).unwrap();
    assert_eq!(json, format!("\"{NUMERICA}\""));
    assert_eq!(serde_json::from_str::<ChaveAcesso>(&json).unwrap(), c);
    assert!(serde_json::from_str::<ChaveAcesso>(&format!("\"{}\"", trocar(49, "2"))).is_err());
    assert!(serde_json::from_str::<Cnpj>("\"11222333000180\"").is_err());
    assert!(serde_json::from_str::<AnoMes>(r#"{"ano":2026,"mes":13}"#).is_err());

    let partes = serde_json::to_string(&componentes()).unwrap();
    assert_eq!(
        serde_json::from_str::<ComponentesChave>(&partes).unwrap(),
        componentes()
    );
    assert_eq!(
        serde_json::to_string(&TipoEvento::Cancelamento).unwrap(),
        "\"101101\""
    );
}

#[test]
fn erro_nao_repete_o_valor_recebido() {
    let e = "11222333000180".parse::<Cnpj>().unwrap_err().to_string();
    assert!(!e.contains("11222333000180"), "{e}");
}
