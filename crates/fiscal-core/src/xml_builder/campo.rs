//! Campos conferidos contra o leiaute antes de virar XML.
//!
//! Cada função devolve a tag pronta ou um erro com o nome do campo.

use crate::FiscalError;
use crate::xml_utils::{TagContent, tag};

fn conferido(nome: &str, valor: &str, valido: bool, regra: &str) -> Result<String, FiscalError> {
    if valido {
        Ok(tag(nome, &[], TagContent::Text(valor)))
    } else {
        Err(FiscalError::InvalidTaxData(format!(
            "{nome}: \"{valor}\" não vale, {regra}"
        )))
    }
}

/// Valor de uma lista fechada.
pub(crate) fn codigo(nome: &str, valor: &str, aceitos: &[&str]) -> Result<String, FiscalError> {
    let regra = format!("use {}", aceitos.join(", "));
    conferido(nome, valor, aceitos.contains(&valor), &regra)
}

/// Só dígitos, com um dos tamanhos.
pub(crate) fn digitos(nome: &str, valor: &str, tamanhos: &[usize]) -> Result<String, FiscalError> {
    let valido = tamanhos.contains(&valor.len()) && valor.bytes().all(|b| b.is_ascii_digit());
    let tamanhos: Vec<_> = tamanhos.iter().map(ToString::to_string).collect();
    let regra = format!("use {} dígitos", tamanhos.join(" ou "));
    conferido(nome, valor, valido, &regra)
}

/// Texto do tipo `TString`: caracteres até `ÿ`, sem espaço nas pontas.
pub(crate) fn texto(
    nome: &str,
    valor: &str,
    minimo: usize,
    maximo: usize,
) -> Result<String, FiscalError> {
    let regra = format!("use de {minimo} a {maximo} caracteres do Latin-1, sem espaço nas pontas");
    conferido(nome, valor, texto_valido(valor, minimo, maximo), &regra)
}

pub(crate) fn texto_valido(valor: &str, minimo: usize, maximo: usize) -> bool {
    (minimo..=maximo).contains(&valor.chars().count())
        && valor.chars().all(|c| (' '..='ÿ').contains(&c))
        && !valor.starts_with(' ')
        && !valor.ends_with(' ')
}

/// Chave de acesso, com CNPJ alfanumérico ou não.
pub(crate) fn chave(nome: &str, valor: &str) -> Result<String, FiscalError> {
    let valido = valor.len() == 44
        && valor
            .bytes()
            .enumerate()
            .all(|(i, b)| b.is_ascii_digit() || ((6..18).contains(&i) && b.is_ascii_uppercase()));
    conferido(
        nome,
        valor,
        valido,
        "use uma chave de acesso de 44 posições",
    )
}

/// CNPJ, alfanumérico ou não.
pub(crate) fn cnpj(nome: &str, valor: &str) -> Result<String, FiscalError> {
    conferido(
        nome,
        valor,
        cnpj_valido(valor),
        "use as 14 posições do CNPJ, sem pontuação",
    )
}

fn cnpj_valido(valor: &str) -> bool {
    valor.len() == 14
        && valor
            .bytes()
            .enumerate()
            .all(|(i, b)| b.is_ascii_digit() || (i < 12 && b.is_ascii_uppercase()))
}

/// Raiz do CNPJ, com 8 posições.
pub(crate) fn base_cnpj(nome: &str, valor: &str) -> Result<String, FiscalError> {
    let valido = valor.len() == 8
        && valor
            .bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase());
    conferido(nome, valor, valido, "use as 8 primeiras posições do CNPJ")
}

/// `gIdentificacaoAdicional`, com CPF ou CNPJ.
pub(crate) fn identificacao_adicional(valor: &str) -> Result<String, FiscalError> {
    let documento = if valor.len() == 11 {
        digitos("CPFAdicional", valor, &[11])?
    } else {
        cnpj("CNPJAdicional", valor)?
    };
    Ok(tag(
        "gIdentificacaoAdicional",
        &[],
        TagContent::Children(vec![documento]),
    ))
}

/// Decimal com até 11 inteiros e 10 casas (`TDec_1110v`).
pub(crate) fn decimal_1110(nome: &str, valor: &str) -> Result<String, FiscalError> {
    let (inteiro, casas) = valor.split_once('.').unwrap_or((valor, "0"));
    let digitos = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let valido = (1..=11).contains(&inteiro.len())
        && (1..=10).contains(&casas.len())
        && digitos(inteiro)
        && digitos(casas)
        && (inteiro == "0" || !inteiro.starts_with('0'));
    conferido(
        nome,
        valor,
        valido,
        "use até 11 dígitos inteiros e 10 decimais, com ponto",
    )
}

/// Valor em reais, que o leiaute não aceita negativo.
pub(crate) fn valor(nome: &str, valor: crate::newtypes::Cents) -> Result<String, FiscalError> {
    let texto = valor.to_string();
    let valido = (0..1_000_000_000_000_000).contains(&valor.0);
    conferido(nome, &texto, valido, "use de 0 a 13 dígitos inteiros")
}

/// Base64 de um conteúdo que não pode ser vazio.
pub(crate) fn base64(nome: &str, valor: &str) -> Result<String, FiscalError> {
    use base64::Engine as _;
    let decodificado = base64::engine::general_purpose::STANDARD.decode(valor);
    let valido = decodificado.is_ok_and(|bytes| !bytes.is_empty());
    conferido(nome, valor, valido, "use base64")
}

/// Quantidade de ocorrências de um grupo repetido.
pub(crate) fn ocorrencias(nome: &str, quantidade: usize, maximo: usize) -> Result<(), FiscalError> {
    if quantidade <= maximo {
        return Ok(());
    }
    Err(FiscalError::InvalidTaxData(format!(
        "{nome}: no máximo {maximo}, vieram {quantidade}"
    )))
}
