//! Grupos da reforma tributária que não são de imposto: identificação do produto,
//! valor líquido, vínculo com o pagamento e provedor de assinatura (PAA).

use serde::{Deserialize, Serialize};

use crate::newtypes::Cents;

/// Valor do item sem nenhum tributo: `vUnComLiq` e `vProdLiq` (NT 2026.008).
///
/// O leiaute exige os dois campos juntos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[non_exhaustive]
pub struct ValorLiquidoData {
    /// Valor unitário (`vUnComLiq`), com até 10 casas, por exemplo `"9.1234567891"`.
    pub v_un_com_liq: String,
    /// Valor do item (`vProdLiq`).
    pub v_prod_liq: Cents,
}

impl ValorLiquidoData {
    /// Cria o par de valores.
    pub fn new(v_un_com_liq: impl Into<String>, v_prod_liq: Cents) -> Self {
        Self {
            v_un_com_liq: v_un_com_liq.into(),
            v_prod_liq,
        }
    }
}

/// Identificação do produto (`identProd`, Grupo LC01 da NT 2025.002).
///
/// No leiaute ela ocupa o lugar de `veicProd`, `med`, `arma`, `comb` e `nRECOPI`, por
/// isso não pode ir no mesmo item que um deles.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[non_exhaustive]
pub struct IdentProdData {
    /// Tipo da identificação (`tpIdentProd`): `"01"` RENAVAM, `"02"` TIE ou PRPM,
    /// `"03"` RAB, `"04"` IMEI, `"05"` número de série, `"90"` rastreamento de terceiro,
    /// `"91"` outra comprovação, `"99"` sem controle.
    pub tp_ident_prod: Option<String>,
    /// Códigos de identificação (`cIdentProd`), até 500, de 2 a 50 caracteres.
    #[serde(default)]
    pub c_ident_prod: Vec<String>,
    /// Se é veículo automotor (`indAutomotor`).
    pub ind_automotor: Option<bool>,
}

impl IdentProdData {
    /// Cria o grupo com o tipo e os códigos.
    pub fn new(tp_ident_prod: impl Into<String>, c_ident_prod: Vec<String>) -> Self {
        Self {
            tp_ident_prod: Some(tp_ident_prod.into()),
            c_ident_prod,
            ind_automotor: None,
        }
    }
    /// Define se é veículo automotor.
    pub fn ind_automotor(mut self, v: bool) -> Self {
        self.ind_automotor = Some(v);
        self
    }
}

/// Transação de pagamento vinculada à nota (`gPgto` de `gPgtoVinc`, NT 2026.006).
///
/// O atributo `nPag` sai da posição na lista, a partir de 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[non_exhaustive]
pub struct PgtoVincData {
    /// Identificador da transação (`idTransacao`), de 2 a 35 caracteres, sem repetir
    /// na nota.
    pub id_transacao: String,
    /// Meio de pagamento (`tpMeioPgto`), 2 dígitos.
    pub tp_meio_pgto: String,
    /// CNPJ de quem recebe (`CNPJReceb`).
    pub cnpj_receb: String,
    /// Base do CNPJ do prestador de serviço de pagamento (`CNPJBasePSP`).
    pub cnpj_base_psp: String,
}

impl PgtoVincData {
    /// Cria o vínculo com uma transação.
    pub fn new(
        id_transacao: impl Into<String>,
        tp_meio_pgto: impl Into<String>,
        cnpj_receb: impl Into<String>,
        cnpj_base_psp: impl Into<String>,
    ) -> Self {
        Self {
            id_transacao: id_transacao.into(),
            tp_meio_pgto: tp_meio_pgto.into(),
            cnpj_receb: cnpj_receb.into(),
            cnpj_base_psp: cnpj_base_psp.into(),
        }
    }
}

/// Provedor de Assinatura e Autorização (`infPAA`, NT 2026.001).
///
/// A assinatura é do atributo `Id` da nota (`NFe` seguido da chave de acesso), então o
/// grupo só pode ser montado depois do XML: veja
/// [`add_inf_paa`](crate::xml_builder::add_inf_paa).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[non_exhaustive]
pub struct InfPaaData {
    /// CNPJ do provedor (`CNPJPAA`).
    pub cnpj_paa: String,
    /// `Id` da nota assinado com RSA e SHA-1, em base64 (`SignatureValue`).
    pub signature_value: String,
    /// Módulo da chave pública, em base64 (`Modulus`).
    pub modulus: String,
    /// Expoente da chave pública, em base64 (`Exponent`), em geral `"AQAB"`.
    pub exponent: String,
}

impl InfPaaData {
    /// Cria o grupo.
    pub fn new(
        cnpj_paa: impl Into<String>,
        signature_value: impl Into<String>,
        modulus: impl Into<String>,
        exponent: impl Into<String>,
    ) -> Self {
        Self {
            cnpj_paa: cnpj_paa.into(),
            signature_value: signature_value.into(),
            modulus: modulus.into(),
            exponent: exponent.into(),
        }
    }
}
