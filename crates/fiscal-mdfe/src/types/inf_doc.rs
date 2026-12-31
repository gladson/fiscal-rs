//! Bloco `<infDoc>` — documentos fiscais vinculados ao MDF-e 3.00.

use serde::{Deserialize, Deserializer, Serialize};

#[cfg(feature = "ts")]
use ts_rs::TS;

/// `<infDoc>` — documentos fiscais vinculados agrupados por município de descarregamento.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct InfDoc {
    /// `infMunDescarga` — um grupo por município de descarregamento (1 a 1000).
    pub inf_mun_descarga: Vec<MunDescarga>,
}

/// `infMunDescarga` — documentos descarregados em um município.
///
/// Os campos `inf_nfe`, `inf_cte` e `inf_mdfe` aceitam objetos completos
/// ([`InfNfe`], [`InfCte`], [`InfMdfeTransp`]) ou, na desserialização JSON,
/// strings simples com apenas a chave de acesso (44 dígitos).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct MunDescarga {
    /// `cMunDescarga` — código IBGE do município de descarregamento (7 dígitos).
    pub c_mun: String,
    /// `xMunDescarga` — nome do município de descarregamento.
    pub x_mun: String,
    /// `infNFe` — NF-e vinculadas ao município de descarregamento.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "deserialize_doc_vec"
    )]
    pub inf_nfe: Vec<InfNfe>,
    /// `infCTe` — CT-e vinculados ao município de descarregamento.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "deserialize_doc_vec"
    )]
    pub inf_cte: Vec<InfCte>,
    /// `infMDFeTransp` — MDF-e transportados vinculados (modal aquaviário).
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "deserialize_doc_vec"
    )]
    pub inf_mdfe: Vec<InfMdfeTransp>,
}

impl MunDescarga {
    /// Constrói um município de descarregamento apenas com chaves de NF-e.
    pub fn with_nfe_keys(
        c_mun: impl Into<String>,
        x_mun: impl Into<String>,
        keys: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            c_mun: c_mun.into(),
            x_mun: x_mun.into(),
            inf_nfe: keys.into_iter().map(|k| InfNfe::new(k)).collect(),
            inf_cte: Vec::new(),
            inf_mdfe: Vec::new(),
        }
    }

    /// Constrói um município de descarregamento apenas com chaves de CT-e.
    pub fn with_cte_keys(
        c_mun: impl Into<String>,
        x_mun: impl Into<String>,
        keys: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            c_mun: c_mun.into(),
            x_mun: x_mun.into(),
            inf_nfe: Vec::new(),
            inf_cte: keys.into_iter().map(|k| InfCte::new(k)).collect(),
            inf_mdfe: Vec::new(),
        }
    }
}

/// `infCTe` — conhecimento de transporte vinculado ao MDF-e.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct InfCte {
    /// `chCTe` — chave de acesso do CT-e (44 dígitos).
    pub ch_cte: String,
    /// `SegCodBarra` — segundo código de barras (36 dígitos, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seg_cod_barra: Option<String>,
    /// `indReentrega` — indicador de reentrega (`"1"`, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ind_reentrega: Option<String>,
    /// `infUnidTransp` — unidades de transporte utilizadas.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inf_unid_transp: Vec<UnidTransp>,
    /// `peri` — produtos perigosos classificados pela ONU.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub peri: Vec<Peri>,
    /// `infEntregaParcial` — informações de entrega parcial (corte de voo).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inf_entrega_parcial: Option<InfEntregaParcial>,
    /// Grupo opcional `indPrestacaoParcial` + `infNFePrestParcial`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prestacao_parcial: Option<PrestacaoParcial>,
}

impl InfCte {
    /// Cria um [`InfCte`] mínimo contendo apenas a chave de acesso.
    pub fn new(ch_cte: impl Into<String>) -> Self {
        Self {
            ch_cte: ch_cte.into(),
            ..Self::default()
        }
    }
}

impl From<String> for InfCte {
    fn from(ch_cte: String) -> Self {
        Self::new(ch_cte)
    }
}

impl From<&str> for InfCte {
    fn from(ch_cte: &str) -> Self {
        Self::new(ch_cte)
    }
}

/// `infNFe` — nota fiscal eletrônica vinculada ao MDF-e.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct InfNfe {
    /// `chNFe` — chave de acesso da NF-e (44 dígitos).
    pub ch_nfe: String,
    /// `SegCodBarra` — segundo código de barras (36 dígitos, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seg_cod_barra: Option<String>,
    /// `indReentrega` — indicador de reentrega (`"1"`, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ind_reentrega: Option<String>,
    /// `infUnidTransp` — unidades de transporte utilizadas.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inf_unid_transp: Vec<UnidTransp>,
    /// `peri` — produtos perigosos classificados pela ONU.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub peri: Vec<Peri>,
}

impl InfNfe {
    /// Cria um [`InfNfe`] mínimo contendo apenas a chave de acesso.
    pub fn new(ch_nfe: impl Into<String>) -> Self {
        Self {
            ch_nfe: ch_nfe.into(),
            ..Self::default()
        }
    }
}

impl From<String> for InfNfe {
    fn from(ch_nfe: String) -> Self {
        Self::new(ch_nfe)
    }
}

impl From<&str> for InfNfe {
    fn from(ch_nfe: &str) -> Self {
        Self::new(ch_nfe)
    }
}

/// `infMDFeTransp` — MDF-e transportado vinculado (modal aquaviário).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct InfMdfeTransp {
    /// `chMDFe` — chave de acesso do MDF-e transportado (44 dígitos).
    pub ch_mdfe: String,
    /// `indReentrega` — indicador de reentrega (`"1"`, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ind_reentrega: Option<String>,
    /// `infUnidTransp` — unidades de transporte utilizadas.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inf_unid_transp: Vec<UnidTransp>,
    /// `peri` — produtos perigosos classificados pela ONU.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub peri: Vec<Peri>,
}

impl InfMdfeTransp {
    /// Cria um [`InfMdfeTransp`] mínimo contendo apenas a chave de acesso.
    pub fn new(ch_mdfe: impl Into<String>) -> Self {
        Self {
            ch_mdfe: ch_mdfe.into(),
            ..Self::default()
        }
    }
}

impl From<String> for InfMdfeTransp {
    fn from(ch_mdfe: String) -> Self {
        Self::new(ch_mdfe)
    }
}

impl From<&str> for InfMdfeTransp {
    fn from(ch_mdfe: &str) -> Self {
        Self::new(ch_mdfe)
    }
}

/// `TUnidadeTransp` (`infUnidTransp`) — unidade de transporte (carreta, reboque, vagão etc.).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct UnidTransp {
    /// `tpUnidTransp` — tipo: `1` Rod. Tração, `2` Rod. Reboque, `3` Navio,
    /// `4` Balsa, `5` Aeronave, `6` Vagão, `7` Outros.
    pub tp_unid_transp: String,
    /// `idUnidTransp` — identificação da unidade (`[A-Z0-9]{1,20}`, ex.: placa).
    pub id_unid_transp: String,
    /// `lacUnidTransp` — números de lacres (`<lacUnidTransp><nLacre>`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lac_unid_transp: Vec<String>,
    /// `infUnidCarga` — unidades de carga associadas (containers, pallets, ULD).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inf_unid_carga: Vec<UnidCarga>,
    /// `qtdRat` — quantidade rateada em decimal exato (ex.: `"50.00"`, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qtd_rat: Option<String>,
}

/// `TUnidCarga` (`infUnidCarga`) — unidade de carga (container, ULD, pallet, outros).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct UnidCarga {
    /// `tpUnidCarga` — tipo: `1` Container, `2` ULD, `3` Pallet, `4` Outros.
    pub tp_unid_carga: String,
    /// `idUnidCarga` — identificação da unidade de carga (`[A-Z0-9]{1,20}`).
    pub id_unid_carga: String,
    /// `lacUnidCarga` — números de lacres (`<lacUnidCarga><nLacre>`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lac_unid_carga: Vec<String>,
    /// `qtdRat` — quantidade rateada em decimal exato (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qtd_rat: Option<String>,
}

/// `peri` — produto perigoso classificado pela ONU.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct Peri {
    /// `nONU` — número ONU (4 dígitos ou `"ND"`).
    pub n_onu: String,
    /// `xNomeAE` — nome apropriado para embarque (1–150 caracteres, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_nome_ae: Option<String>,
    /// `xClaRisco` — classe ou subclasse de risco (1–40 caracteres, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_cla_risco: Option<String>,
    /// `grEmb` — grupo de embalagem (1–6 caracteres, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gr_emb: Option<String>,
    /// `qTotProd` — quantidade total por produto (1–20 caracteres).
    pub q_tot_prod: String,
    /// `qVolTipo` — quantidade e tipo de volumes (1–60 caracteres, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub q_vol_tipo: Option<String>,
}

/// `infEntregaParcial` — entrega parcial (corte de voo) em `infCTe`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct InfEntregaParcial {
    /// `qtdTotal` — quantidade total de volumes em decimal exato (4 casas, ex.: `"10.0000"`).
    pub qtd_total: String,
    /// `qtdParcial` — quantidade enviada no MDF-e em decimal exato (4 casas, ex.: `"4.0000"`).
    pub qtd_parcial: String,
}

/// Grupo `indPrestacaoParcial` + `infNFePrestParcial` em `infCTe`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct PrestacaoParcial {
    /// `indPrestacaoParcial` — indicador de prestação parcial (padrão `"1"`).
    #[serde(default = "default_um")]
    pub ind_prestacao_parcial: String,
    /// `infNFePrestParcial` — chaves das NF-e entregues do CT-e relacionado (ao menos uma).
    pub ch_nfe: Vec<String>,
}

fn default_um() -> String {
    "1".to_string()
}

/// Permite desserializar uma lista contendo strings simples (chaves de acesso)
/// ou objetos estruturados completos.
fn deserialize_doc_vec<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + From<String>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum StringOrStruct<T> {
        Str(String),
        Struct(T),
    }

    let items = Vec::<StringOrStruct<T>>::deserialize(deserializer)?;
    Ok(items
        .into_iter()
        .map(|item| match item {
            StringOrStruct::Str(s) => T::from(s),
            StringOrStruct::Struct(v) => v,
        })
        .collect())
}
