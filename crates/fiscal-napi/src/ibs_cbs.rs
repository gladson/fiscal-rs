//! Cálculo e conferência do IBS e da CBS para o Node.js. **Experimental**, como o crate
//! `fiscalbr-ibscbs`.

use fiscal_core::newtypes::{Cents, Rate4};
use fiscal_core::types::InvoiceBuildData;
use fiscal_ibscbs::adaptadores::nfe::{ItemDaNota, calcular};
use fiscal_ibscbs::nfse::{conferir_dps, conferir_nfse as conferir_grupo, ler_nfse};
use fiscal_ibscbs::{
    conferir_campos_nfe, conferir_nfe as conferir_valores, conferir_valor_total_nfe,
};
use napi_derive::napi;
use serde_json::Value;

/// Regra de validação que o documento não cumpre.
///
/// @experimental
#[napi(object)]
pub struct Divergencia {
    /// Número do item. Falta nas regras da nota toda.
    pub item: Option<u32>,
    /// Código da regra, como `'UB67-10'` na NF-e ou `'E1582'` na NFS-e. Começa com
    /// `'fiscalbr:'` quando não há código oficial.
    pub regra: String,
    /// Código oficial da rejeição, como 1069. Falta quando nenhum foi publicado.
    pub rejeicao: Option<u16>,
    /// O que está errado, com o valor esperado quando há um.
    pub motivo: String,
}

impl From<fiscal_ibscbs::Divergencia> for Divergencia {
    fn from(d: fiscal_ibscbs::Divergencia) -> Self {
        Self {
            item: d.item,
            regra: d.regra.into(),
            rejeicao: d.rejeicao,
            motivo: d.motivo,
        }
    }
}

/// Item para `calcularIbsCbs`.
///
/// @experimental
#[napi(object)]
pub struct ItemIbsCbs {
    /// CST do IBS e da CBS, 3 dígitos.
    pub cst: String,
    /// Classificação tributária, 6 dígitos. A redução de alíquota sai dela.
    pub c_class_trib: String,
    /// Base de cálculo, em centavos.
    #[napi(ts_type = "Cents")]
    pub base: i64,
    /// Percentual diferido dos três tributos, em décimos de milésimo de ponto
    /// percentual: `250000` é 25%. Só nos códigos que exigem `gDif`.
    #[napi(ts_type = "Rate4")]
    pub diferimento: Option<i64>,
}

/// Resultado de `calcularIbsCbs`.
///
/// @experimental
#[napi(object, object_from_js = false)]
pub struct IbsCbsCalculado {
    /// Vai em `ibsCbs` de cada item da nota, na ordem recebida.
    #[napi(ts_type = "IbsCbsData[]")]
    pub itens: Vec<Value>,
    /// Vai em `ibsCbsTot` da nota.
    #[napi(ts_type = "IbsCbsTotData")]
    pub total: Value,
}

fn erro(e: impl std::fmt::Display) -> napi::Error {
    napi::Error::from_reason(e.to_string())
}

/// Calcula o IBS e a CBS dos itens de uma NF-e ou NFC-e e os totais.
///
/// `data` é a data de emissão, em AAAA-MM-DD, e escolhe a alíquota: há tabela para 2026
/// e 2027. O cálculo cobre alíquota padrão, redução e diferimento. Lança um erro se o
/// código exige outro grupo, como `gTribRegular`. Não trata compra governamental.
///
/// @experimental A base de cálculo é responsabilidade de quem chama.
#[napi]
pub fn calcular_ibs_cbs(data: String, itens: Vec<ItemIbsCbs>) -> napi::Result<IbsCbsCalculado> {
    let data = data.parse().map_err(erro)?;
    let itens: Vec<_> = itens
        .into_iter()
        .map(|i| {
            let mut item = ItemDaNota::new(i.cst, i.c_class_trib, Cents(i.base));
            item.diferimento = i.diferimento.map(Rate4);
            item
        })
        .collect();
    let nota = calcular(data, &itens).map_err(erro)?;
    let json = nota.itens.iter().map(serde_json::to_value);
    Ok(IbsCbsCalculado {
        itens: json.collect::<Result<_, _>>().map_err(erro)?,
        total: serde_json::to_value(&nota.total).map_err(erro)?,
    })
}

/// Aponta as regras da reforma que a NF-e ou a NFC-e não cumpre, sem alterar a nota.
///
/// Recebe a mesma entrada de `buildInvoice`, com `schemaVersion` `'pL010'`. Confere os
/// valores do IBS e da CBS, os totais e os campos novos. Uma lista vazia não garante a
/// autorização: há regras que a biblioteca não confere.
///
/// Com `valorTotal` igual a `true`, confere também `vItem` e `vNFTot`, cujas regras ainda
/// não estão em vigor e só `calculationMethod: 'rtcByDate'` cumpre.
///
/// @experimental
#[napi]
pub fn conferir_nfe(
    #[napi(ts_arg_type = "InvoiceBuildData")] config: Value,
    valor_total: Option<bool>,
) -> napi::Result<Vec<Divergencia>> {
    let nota: InvoiceBuildData =
        serde_json::from_value(config).map_err(|e| erro(format!("Invalid config: {e}")))?;
    let mut divergencias = conferir_valores(&nota).map_err(erro)?;
    divergencias.extend(conferir_campos_nfe(&nota).map_err(erro)?);
    if valor_total == Some(true) {
        divergencias.extend(conferir_valor_total_nfe(&nota).map_err(erro)?);
    }
    Ok(divergencias.into_iter().map(Into::into).collect())
}

/// Lê o XML de uma NFS-e nacional 1.02 devolvida e aponta as regras do IBS e da CBS que
/// ela não cumpre. Devolve `null` se a nota não tem IBS nem CBS.
///
/// **Não valida a assinatura** nem o esquema e não consulta o Sistema Nacional: uma lista
/// vazia não prova que a nota é verdadeira ou está ativa. Também não é uma conferência
/// fiscal completa.
///
/// @experimental
#[napi]
pub fn conferir_nfse(xml: String) -> napi::Result<Option<Vec<Divergencia>>> {
    let Some(nota) = ler_nfse(xml).map_err(erro)? else {
        return Ok(None);
    };
    let mut divergencias = conferir_dps(&nota.operacao);
    divergencias.extend(conferir_grupo(&nota.operacao, nota.ibs_cbs.as_ref()).map_err(erro)?);
    Ok(Some(divergencias.into_iter().map(Into::into).collect()))
}
