//! Bloco `<ide>` — identificação do MDF-e 3.00.

use serde::{Deserialize, Serialize};

#[cfg(feature = "ts")]
use ts_rs::TS;

/// `<ide>` — bloco de identificação do MDF-e.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct Ide {
    /// `cUF` — código IBGE da UF do emitente (2 dígitos).
    pub c_uf: String,
    /// `tpAmb` — ambiente: `1` produção, `2` homologação.
    pub tp_amb: String,
    /// `tpEmit` — tipo do emitente: `1` prestador, `2` carga própria, `3` globalizado.
    pub tp_emit: String,
    /// `tpTransp` — tipo do transportador: `1` ETC, `2` TAC, `3` CTC (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tp_transp: Option<String>,
    /// `serie` — série do documento.
    pub serie: u32,
    /// `nMDF` — número sequencial do MDF-e.
    pub n_mdf: u32,
    /// `modal` — modalidade: `1` rodoviário, `2` aéreo, `3` aquaviário, `4` ferroviário.
    pub modal: String,
    /// `dhEmi` — data e hora de emissão.
    pub dh_emi: fiscal_core::FiscalDateTime,
    /// `tpEmis` — forma de emissão: `1` normal, `2` contingência, `3` NFF.
    pub tp_emis: String,
    /// `procEmi` — processo de emissão (padrão `0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proc_emi: Option<String>,
    /// `verProc` — versão do aplicativo emissor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ver_proc: Option<String>,
    /// `UFIni` — sigla da UF de carregamento.
    pub uf_ini: String,
    /// `UFFim` — sigla da UF de descarregamento.
    pub uf_fim: String,
    /// `infMunCarrega` — municípios de carregamento (1 a 50).
    pub inf_mun_carrega: Vec<MunCarrega>,
    /// `infPercurso` — siglas das UFs de percurso em ordem (0 a 25).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inf_percurso: Vec<String>,
    /// `dhIniViagem` — data e hora previstas de início da viagem (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dh_ini_viagem: Option<fiscal_core::FiscalDateTime>,
    /// `indCanalVerde` — indicador de participação no Canal Verde (`"1"`, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ind_canal_verde: Option<String>,
    /// `indCarregaPosterior` — indicador de carga posterior via evento de inclusão de DF-e (`"1"`, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ind_carrega_posterior: Option<String>,
}

/// `infMunCarrega` — um município de carregamento.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct MunCarrega {
    /// `cMunCarrega` — código IBGE do município (7 dígitos).
    pub c_mun: String,
    /// `xMunCarrega` — nome do município.
    pub x_mun: String,
}
