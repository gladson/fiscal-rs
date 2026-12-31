//! Valores e códigos no formato impresso. Nenhuma conta usa ponto flutuante.

use fiscal_core::newtypes::Cents;
use fiscal_core::{FiscalDate, FiscalDateTime};

use crate::PdfError;

/// `123456` centavos viram `1.234,56`.
pub(crate) fn money(value: Cents) -> String {
    let cents = value.0.unsigned_abs();
    let sign = if value.0 < 0 { "-" } else { "" };
    format!(
        "{sign}{},{:02}",
        thousands(&(cents / 100).to_string()),
        cents % 100
    )
}

fn thousands(digits: &str) -> String {
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// Decimal do XML com vírgula e milhar. Tira os zeros finais além de `min` casas.
/// Um texto que não é decimal sai como veio.
pub(crate) fn decimal(text: &str, min: usize) -> String {
    let text = text.trim();
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", text),
    };
    let (int, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let only_digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if int.is_empty() || !only_digits(int) || !only_digits(fraction) {
        return text.to_owned();
    }
    let int = match int.trim_start_matches('0') {
        "" => "0",
        int => int,
    };
    let fraction = format!("{:0<min$}", fraction.trim_end_matches('0'));
    let comma = if fraction.is_empty() { "" } else { "," };
    format!("{sign}{}{comma}{fraction}", thousands(int))
}

/// Dinheiro do XML em centavos.
pub(crate) fn cents(field: &str, text: &str) -> Result<Cents, PdfError> {
    let invalid = || PdfError::InvalidXml(format!("{field} não é um valor em reais: {text:?}"));
    let (int, fraction) = text.trim().split_once('.').unwrap_or((text.trim(), "00"));
    let (digits, zeros) = fraction.split_at_checked(2).unwrap_or((fraction, ""));
    let all_digits =
        !int.is_empty() && format!("{int}{digits}").bytes().all(|b| b.is_ascii_digit());
    if !all_digits || !zeros.bytes().all(|b| b == b'0') {
        return Err(invalid());
    }
    let value = format!("{int}{digits:0<2}")
        .parse()
        .map_err(|_| invalid())?;
    Ok(Cents(value))
}

/// CNPJ, inclusive alfanumérico, ou CPF. Outros textos saem como vieram.
pub(crate) fn tax_id(text: &str) -> String {
    match text.len() {
        14 => mask(text, "##.###.###/####-##"),
        11 => mask(text, "###.###.###-##"),
        _ => text.to_owned(),
    }
}

pub(crate) fn zip_code(text: &str) -> String {
    match text.len() {
        8 => mask(text, "#####-###"),
        _ => text.to_owned(),
    }
}

pub(crate) fn phone(text: &str) -> String {
    match text.len() {
        10 => mask(text, "(##) ####-####"),
        11 => mask(text, "(##) #####-####"),
        _ => text.to_owned(),
    }
}

/// Número da nota, com nove dígitos: `000.001.234`.
pub(crate) fn document_number(number: u32) -> String {
    mask(&format!("{number:09}"), "###.###.###")
}

/// Chave em blocos de quatro.
pub(crate) fn access_key(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    let blocks: Vec<String> = chars.chunks(4).map(|c| c.iter().collect()).collect();
    blocks.join(" ")
}

fn mask(text: &str, mask: &str) -> String {
    let mut chars = text.chars();
    mask.chars()
        .map(|m| match m {
            '#' => chars.next().unwrap_or(' '),
            m => m,
        })
        .collect()
}

pub(crate) fn date(date: FiscalDate) -> String {
    format!("{:02}/{:02}/{:04}", date.day(), date.month(), date.year())
}

/// `2027-03-01` vira `01/03/2027`. Outros textos saem como vieram.
pub(crate) fn iso_date(text: &str) -> String {
    text.parse().map_or_else(|_| text.to_owned(), date)
}

/// Data e hora de um texto como `2026-10-05T10:30:00-04:00`, com ou sem fuso.
pub(crate) fn iso_date_time(text: &str) -> String {
    match text.split_once('T') {
        Some((date, time)) => {
            let time = time.get(..8).unwrap_or(time);
            format!("{} {time}", iso_date(date))
        }
        None => iso_date(text),
    }
}

pub(crate) fn time(at: FiscalDateTime) -> String {
    format!("{:02}:{:02}:{:02}", at.hour(), at.minute(), at.second())
}

pub(crate) fn date_time(at: FiscalDateTime) -> String {
    format!("{} {}", date(at.date()), time(at))
}

/// Junta as partes que não estão vazias.
pub(crate) fn join(parts: &[&str], separator: &str) -> String {
    let parts: Vec<&str> = parts
        .iter()
        .copied()
        .filter(|p| !p.trim().is_empty())
        .collect();
    parts.join(separator)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dinheiro_e_decimais() {
        assert_eq!(money(Cents(123_456_789)), "1.234.567,89");
        assert_eq!(money(Cents(5)), "0,05");
        assert_eq!(money(Cents(-100_000)), "-1.000,00");
        assert_eq!(decimal("1234.5600000000", 2), "1.234,56");
        assert_eq!(decimal("0010", 0), "10");
        assert_eq!(decimal("0.1235", 2), "0,1235");
        assert_eq!(decimal("7", 2), "7,00");
        assert_eq!(decimal("isento", 2), "isento");
    }

    #[test]
    fn centavos_do_xml() {
        assert_eq!(cents("vCBS", "104.00").unwrap(), Cents(10_400));
        assert_eq!(cents("vCBS", "104.5").unwrap(), Cents(10_450));
        assert_eq!(cents("vCBS", "104").unwrap(), Cents(10_400));
        assert_eq!(cents("vCBS", "1.2300").unwrap(), Cents(123));
        for text in ["", "1,00", "-1.00", "1.001", ".50", "é.00"] {
            assert!(cents("vCBS", text).is_err(), "{text}");
        }
    }

    #[test]
    fn codigos() {
        assert_eq!(tax_id("12345678000199"), "12.345.678/0001-99");
        assert_eq!(tax_id("12ABC34501DE35"), "12.ABC.345/01DE-35");
        assert_eq!(tax_id("12345678901"), "123.456.789-01");
        assert_eq!(zip_code("69000000"), "69000-000");
        assert_eq!(phone("92999998888"), "(92) 99999-8888");
        assert_eq!(document_number(1234), "000.001.234");
        assert_eq!(access_key("123456789"), "1234 5678 9");
        assert_eq!(iso_date("2027-03-01"), "01/03/2027");
    }
}
