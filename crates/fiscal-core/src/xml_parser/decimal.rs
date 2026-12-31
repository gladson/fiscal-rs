//! Conversão de decimais do XML para inteiros, sem ponto flutuante.

use super::node::XmlNode;
use crate::FiscalError;
use crate::newtypes::{Cents, Rate, Rate4};

/// O que fazer com casas decimais além da precisão do tipo de destino.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Excess {
    /// Só aceita zeros: usado em valores monetários.
    Reject,
    /// Arredonda meio para cima, para longe do zero.
    Round,
}

/// Lê um decimal com ponto e devolve o valor multiplicado por `10^places`.
fn scaled(text: &str, places: usize, excess: Excess) -> Option<i64> {
    let text = text.trim();
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (integer, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let numeric = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if integer.is_empty() || !numeric(integer) || !numeric(fraction) {
        return None;
    }
    let (kept, dropped) = fraction.split_at(fraction.len().min(places));
    if excess == Excess::Reject && dropped.bytes().any(|b| b != b'0') {
        return None;
    }
    let mut value: i64 = 0;
    let padding = std::iter::repeat_n(b'0', places - kept.len());
    for digit in integer.bytes().chain(kept.bytes()).chain(padding) {
        value = value
            .checked_mul(10)?
            .checked_add(i64::from(digit - b'0'))?;
    }
    if dropped.as_bytes().first().is_some_and(|b| *b >= b'5') {
        value = value.checked_add(1)?;
    }
    Some(if negative { -value } else { value })
}

impl XmlNode {
    fn decimal(
        &self,
        name: &str,
        places: usize,
        excess: Excess,
    ) -> Result<Option<i64>, FiscalError> {
        self.value(name)
            .map(|v| scaled(v, places, excess).ok_or_else(|| self.invalid(name, v)))
            .transpose()
    }

    /// Valor monetário de um filho, em centavos.
    ///
    /// # Errors
    ///
    /// Devolve [`FiscalError::XmlParsing`] se o texto não for um decimal ou tiver fração de
    /// centavo.
    pub fn cents(&self, name: &str) -> Result<Option<Cents>, FiscalError> {
        Ok(self.decimal(name, 2, Excess::Reject)?.map(Cents))
    }

    /// Valor monetário obrigatório de um filho, em centavos.
    ///
    /// # Errors
    ///
    /// Como em [`XmlNode::cents`], e também [`FiscalError::MissingRequiredField`] se o filho não
    /// existir.
    pub fn required_cents(&self, name: &str) -> Result<Cents, FiscalError> {
        self.cents(name)?.ok_or_else(|| self.missing(name))
    }

    /// Valor de um filho em centavos, arredondado quando o XML traz mais de duas casas.
    pub(crate) fn rounded_cents(&self, name: &str) -> Result<Option<Cents>, FiscalError> {
        Ok(self.decimal(name, 2, Excess::Round)?.map(Cents))
    }

    /// Percentual de um filho, em centésimos.
    pub(crate) fn rate(&self, name: &str) -> Result<Option<Rate>, FiscalError> {
        Ok(self.decimal(name, 2, Excess::Round)?.map(Rate))
    }

    /// Percentual de um filho, em décimos de milésimo.
    pub(crate) fn rate4(&self, name: &str) -> Result<Option<Rate4>, FiscalError> {
        Ok(self.decimal(name, 4, Excess::Round)?.map(Rate4))
    }

    /// Quantidade ou alíquota específica de um filho, multiplicada por 10.000.
    pub(crate) fn ten_thousandths(&self, name: &str) -> Result<Option<i64>, FiscalError> {
        self.decimal(name, 4, Excess::Round)
    }

    /// Quantidade (não monetária) de um filho, no tipo que o modelo da nota já usa.
    pub(crate) fn quantity(&self, name: &str) -> Result<Option<f64>, FiscalError> {
        let Some(text) = self.value(name) else {
            return Ok(None);
        };
        scaled(text, 4, Excess::Round).ok_or_else(|| self.invalid(name, text))?;
        self.parse_value(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converte_sem_ponto_flutuante() {
        let casos = [
            ("0", 2, Some(0)),
            ("1", 2, Some(100)),
            ("1.5", 2, Some(150)),
            ("1234567890123.45", 2, Some(123_456_789_012_345)),
            ("10.0000000000", 2, Some(1000)),
            ("-3.21", 2, Some(-321)),
            ("1.6500", 4, Some(16_500)),
            ("0.005", 2, None),
            ("", 2, None),
            (".5", 2, None),
            ("1,00", 2, None),
            ("1e3", 2, None),
            ("99999999999999999999", 2, None),
        ];
        for (texto, casas, esperado) in casos {
            assert_eq!(scaled(texto, casas, Excess::Reject), esperado, "{texto}");
        }
    }

    #[test]
    fn arredonda_meio_para_longe_do_zero() {
        assert_eq!(scaled("0.005", 2, Excess::Round), Some(1));
        assert_eq!(scaled("-0.005", 2, Excess::Round), Some(-1));
        assert_eq!(scaled("0.0049", 2, Excess::Round), Some(0));
        assert_eq!(scaled("1.23456", 4, Excess::Round), Some(12_346));
    }
}
