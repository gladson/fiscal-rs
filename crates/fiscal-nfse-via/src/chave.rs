use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::documento::{Cnpj, alfanumerico};
use crate::error::{Result, ViaError};
use crate::modulo11;

const CHAVE: &str = "chave de acesso";
const NUMERO_MAXIMO: u64 = 9_999_999_999_999;
const CODIGO_NUMERICO_MAXIMO: u32 = 9_999_999;

/// Ano e mês de emissão, gravados na chave como `AAMM`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "AnoMesSerde")]
pub struct AnoMes {
    ano: u16,
    mes: u8,
}

#[derive(Deserialize)]
struct AnoMesSerde {
    ano: u16,
    mes: u8,
}

impl TryFrom<AnoMesSerde> for AnoMes {
    type Error = ViaError;

    fn try_from(v: AnoMesSerde) -> Result<Self> {
        Self::new(v.ano, v.mes)
    }
}

impl AnoMes {
    /// Aceita anos de 2000 a 2099, os únicos que o leiaute representa.
    pub fn new(ano: u16, mes: u8) -> Result<Self> {
        if !(2000..=2099).contains(&ano) || !(1..=12).contains(&mes) {
            return Err(ViaError::entrada(
                "ano e mês de emissão",
                "esperados ano de 2000 a 2099 e mês de 1 a 12",
            ));
        }
        Ok(Self { ano, mes })
    }

    /// Ano com quatro dígitos.
    pub fn ano(self) -> u16 {
        self.ano
    }

    /// Mês, de 1 a 12.
    pub fn mes(self) -> u8 {
        self.mes
    }
}

/// Partes que formam a chave de acesso, na ordem em que são gravadas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComponentesChave {
    /// Código do trecho de concessão, com 7 dígitos (`cLocOper`).
    pub trecho: String,
    /// Ambiente gerador, com 1 dígito. O Anexo IV não lista os valores
    /// possíveis; confirme com o Ambiente Nacional antes de emitir.
    pub amb_ger: u8,
    /// CNPJ da concessionária.
    pub cnpj: Cnpj,
    /// Número sequencial da nota (`nNFSeVia`), com até 13 dígitos.
    pub numero: u64,
    /// Série da praça, equipamento ou pista, com 3 caracteres `0-9` ou `A-Z`.
    pub serie: String,
    /// Ano e mês de emissão da nota.
    pub ano_mes: AnoMes,
    /// Código numérico escolhido pelo emitente, com até 7 dígitos.
    pub codigo_numerico: u32,
}

impl ComponentesChave {
    /// Monta a chave e calcula o dígito verificador.
    pub fn gerar(&self) -> Result<ChaveAcesso> {
        if self.trecho.len() != 7 || !self.trecho.bytes().all(|c| c.is_ascii_digit()) {
            return Err(ViaError::entrada("código do trecho", "esperados 7 dígitos"));
        }
        if self.amb_ger > 9 {
            return Err(ViaError::entrada("ambiente gerador", "esperado 1 dígito"));
        }
        if self.numero > NUMERO_MAXIMO {
            return Err(ViaError::entrada("nNFSeVia", "esperados até 13 dígitos"));
        }
        if self.serie.len() != 3 || !self.serie.bytes().all(alfanumerico) {
            return Err(ViaError::entrada(
                "serie",
                "esperados 3 caracteres 0-9 ou A-Z",
            ));
        }
        if self.codigo_numerico > CODIGO_NUMERICO_MAXIMO {
            return Err(ViaError::entrada(
                "código numérico",
                "esperados até 7 dígitos",
            ));
        }
        let base = format!(
            "{}{}{}{:013}{}{:02}{:02}{:07}",
            self.trecho,
            self.amb_ger,
            self.cnpj,
            self.numero,
            self.serie,
            self.ano_mes.ano - 2000,
            self.ano_mes.mes,
            self.codigo_numerico,
        );
        let dv = modulo11::digito(&base);
        Ok(ChaveAcesso(format!("{base}{dv}")))
    }
}

/// Chave de acesso da NFS-e Via: 50 posições, com formato, CNPJ, mês e dígito
/// verificador conferidos.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ChaveAcesso(String);

impl ChaveAcesso {
    /// As 50 posições da chave.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Código do trecho de concessão.
    pub fn trecho(&self) -> &str {
        &self.0[..7]
    }

    /// Ambiente gerador.
    pub fn amb_ger(&self) -> &str {
        &self.0[7..8]
    }

    /// CNPJ da concessionária.
    pub fn cnpj(&self) -> &str {
        &self.0[8..22]
    }

    /// Número da nota, com 13 dígitos.
    pub fn numero(&self) -> &str {
        &self.0[22..35]
    }

    /// Série.
    pub fn serie(&self) -> &str {
        &self.0[35..38]
    }

    /// Ano e mês de emissão, como `AAMM`.
    pub fn ano_mes(&self) -> &str {
        &self.0[38..42]
    }

    /// Código numérico, com 7 dígitos.
    pub fn codigo_numerico(&self) -> &str {
        &self.0[42..49]
    }

    /// Dígito verificador.
    pub fn digito_verificador(&self) -> &str {
        &self.0[49..]
    }

    /// Atributo `id` de `infNFSeVia`: `VIA` seguido da chave.
    pub fn id_nfse_via(&self) -> String {
        format!("VIA{}", self.0)
    }

    /// Atributo `id` de `infEventoVia`: `EVT`, a chave, o código do evento e a
    /// sequência com 3 dígitos.
    pub fn id_evento(&self, tipo: TipoEvento, sequencia: u16) -> Result<String> {
        if !(1..=999).contains(&sequencia) {
            return Err(ViaError::entrada("nSeqEvento", "esperado de 1 a 999"));
        }
        Ok(format!("EVT{}{}{sequencia:03}", self.0, tipo.codigo()))
    }
}

impl FromStr for ChaveAcesso {
    type Err = ViaError;

    fn from_str(s: &str) -> Result<Self> {
        let formato = |c: (usize, u8)| match c.0 {
            8..=19 | 35..=37 => alfanumerico(c.1),
            _ => c.1.is_ascii_digit(),
        };
        if s.len() != 50 || !s.bytes().enumerate().all(formato) {
            return Err(ViaError::entrada(
                CHAVE,
                "esperadas 50 posições no formato do leiaute",
            ));
        }
        let chave = Self(s.to_owned());
        chave
            .cnpj()
            .parse::<Cnpj>()
            .map_err(|_| ViaError::entrada(CHAVE, "CNPJ inválido"))?;
        if !("01"..="12").contains(&&chave.ano_mes()[2..]) {
            return Err(ViaError::entrada(CHAVE, "mês de emissão inválido"));
        }
        if chave.digito_verificador() != modulo11::digito(&s[..49]).to_string() {
            return Err(ViaError::entrada(CHAVE, "dígito verificador não confere"));
        }
        Ok(chave)
    }
}

impl fmt::Display for ChaveAcesso {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for ChaveAcesso {
    type Error = ViaError;

    fn try_from(s: String) -> Result<Self> {
        s.parse()
    }
}

impl From<ChaveAcesso> for String {
    fn from(c: ChaveAcesso) -> Self {
        c.0
    }
}

/// Eventos previstos no leiaute 1.01.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TipoEvento {
    /// Cancelamento de NFS-e Via.
    #[serde(rename = "101101")]
    Cancelamento,
    /// Cancelamento de NFS-e Via por substituição.
    #[serde(rename = "105102")]
    CancelamentoPorSubstituicao,
    /// Manifestação do adquirente com aceite.
    #[serde(rename = "203202")]
    ManifestacaoAceite,
    /// Manifestação do adquirente com rejeição.
    #[serde(rename = "203204")]
    ManifestacaoRejeicao,
}

impl TipoEvento {
    /// Código de 6 dígitos do evento.
    pub fn codigo(self) -> &'static str {
        match self {
            Self::Cancelamento => "101101",
            Self::CancelamentoPorSubstituicao => "105102",
            Self::ManifestacaoAceite => "203202",
            Self::ManifestacaoRejeicao => "203204",
        }
    }
}
