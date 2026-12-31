//! Embedded official SEFAZ schema bundles, behind cargo features so a binary
//! only carries the schemas it actually validates against.
//!
//! Enable the `mdfe` feature to embed the MDF-e 3.00 schemas and use
//! `mdfe()`.

#[cfg(feature = "mdfe")]
mod mdfe_300;

#[cfg(feature = "mdfe")]
pub use mdfe_300::{
    mdfe, mdfe_aereo, mdfe_aquav, mdfe_cons_nao_enc, mdfe_cons_sit, mdfe_cons_stat_serv,
    mdfe_dist_dfe, mdfe_ev_alteracao_pagto, mdfe_ev_canc, mdfe_ev_confirma_serv, mdfe_ev_enc,
    mdfe_ev_inc_condutor, mdfe_ev_inc_dfe, mdfe_ev_pagto_oper, mdfe_evento, mdfe_ferrov, mdfe_proc,
    mdfe_proc_evento, mdfe_rodo,
};

#[cfg(feature = "nfe")]
mod nfe_400;

#[cfg(feature = "nfe")]
pub use nfe_400::{
    NFE_DET_EVENTOS, nfe, nfe_det_evento, nfe_dist_dfe, nfe_evento, nfe_inutilizacao, nfe_lote,
    nfe_proc, nfe_proc_evento, nfe_proc_inutilizacao, nfe_ret_dist_dfe,
};

#[cfg(feature = "cte")]
mod cte_400;

#[cfg(feature = "cte")]
pub use cte_400::{cte, cteos, gtve};

#[cfg(feature = "bpe")]
mod bpe_100;

#[cfg(feature = "bpe")]
pub use bpe_100::bpe;

#[cfg(feature = "nfse")]
mod nfse_101;

#[cfg(feature = "nfse")]
pub use nfse_101::{dps, nfse_evento};

/// Schemas oficiais da NFS-e Nacional 1.02 (NT 009).
#[cfg(feature = "nfse_102")]
pub mod nfse_102;

#[cfg(feature = "nfse_102")]
pub use nfse_102::{cnc, dps as dps_102, evento, evento_retorno, nfse};

#[cfg(feature = "nfse-via")]
mod nfse_via_101;

#[cfg(feature = "nfse-via")]
pub use nfse_via_101::{NFSE_VIA_ARQUIVOS, nfse_via, nfse_via_evento};

#[cfg(feature = "abrasf")]
mod abrasf_203;

#[cfg(feature = "abrasf")]
pub use abrasf_203::{abrasf_203, abrasf_gerar_nfse};

#[cfg(feature = "saopaulo")]
mod saopaulo_v01;

#[cfg(feature = "saopaulo")]
pub use saopaulo_v01::sp_lote_rps;

#[cfg(feature = "saopaulo")]
mod saopaulo_v02;

#[cfg(feature = "saopaulo")]
pub use saopaulo_v02::sp_lote_rps_v2;
