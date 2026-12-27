use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::{Result, ViaError};
use crate::modulo11;

/// CNPJ sem pontuação, numérico ou alfanumérico, com dígitos verificadores
/// conferidos.
///
/// ```
/// use fiscal_nfse_via::Cnpj;
///
/// assert!("11222333000181".parse::<Cnpj>().is_ok());
/// assert!("12ABC34501DE35".parse::<Cnpj>().is_ok());
/// assert!("11222333000180".parse::<Cnpj>().is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Cnpj(String);

impl Cnpj {
    /// Os 14 caracteres do CNPJ.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for Cnpj {
    type Err = ViaError;

    fn from_str(s: &str) -> Result<Self> {
        let erro = |motivo: &str| Err(ViaError::entrada("CNPJ", motivo));
        let b = s.as_bytes();
        if b.len() != 14
            || !b[..12].iter().all(|c| alfanumerico(*c))
            || !b[12..].iter().all(u8::is_ascii_digit)
        {
            return erro("esperados 12 caracteres 0-9 ou A-Z e 2 dígitos, sem pontuação");
        }
        if b.iter().all(|c| *c == b[0]) {
            return erro("todos os caracteres são iguais");
        }
        if modulo11::digito(&s[..12]) != b[12] - b'0' || modulo11::digito(&s[..13]) != b[13] - b'0'
        {
            return erro("dígito verificador não confere");
        }
        Ok(Self(s.to_owned()))
    }
}

/// `0-9` ou `A-Z`, os caracteres aceitos no CNPJ e na série.
pub(crate) fn alfanumerico(c: u8) -> bool {
    c.is_ascii_digit() || c.is_ascii_uppercase()
}

impl fmt::Display for Cnpj {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for Cnpj {
    type Error = ViaError;

    fn try_from(s: String) -> Result<Self> {
        s.parse()
    }
}

impl From<Cnpj> for String {
    fn from(c: Cnpj) -> Self {
        c.0
    }
}
