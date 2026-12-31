//! Roteamento: código IBGE do município → provedor municipal.

#![cfg(feature = "client")]

use crate::catalog::{DestinoNfse, resolve_municipio};
use crate::provider::MunicipalProvider;
use crate::providers::tier2::{BETHA, ELOTECH, FIORILLI, PRONIM, PRONIM_202, SINTESE, TRIBUTUS};
use crate::providers::{DSF, GISS, ISSNET, SAOPAULO, SIMPLISS, WEBISS};

/// Todos os provedores municipais registrados.
static ALL: &[&'static dyn MunicipalProvider] = &[
    // Tier 1
    &SAOPAULO,
    &ISSNET,
    &GISS,
    &DSF,
    &WEBISS,
    &SIMPLISS,
    // Tier 2
    &FIORILLI,
    &BETHA,
    &PRONIM,
    &PRONIM_202,
    &ELOTECH,
    &TRIBUTUS,
    &SINTESE,
];

/// Resolve o provedor municipal para um código IBGE (7 dígitos).
///
/// Retorna `None` quando o município opera no Padrão Nacional (Sefin/ADN —
/// usar `fiscal-nfse`) ou ainda não está mapeado no catálogo.
pub fn resolve(ibge: &str) -> Option<&'static dyn MunicipalProvider> {
    ALL.iter().copied().find(|p| p.municipios().contains(&ibge))
}

/// Resolve um provedor registrado pelo nome canônico (insensível a maiúsculas/minúsculas).
///
/// Serve para municípios fora do catálogo: informe `codigo_municipio` e `endpoint_override` no
/// [`crate::provider::ProviderCtx`].
pub fn resolve_por_nome(nome: &str) -> Option<&'static dyn MunicipalProvider> {
    ALL.iter()
        .copied()
        .find(|p| p.nome().eq_ignore_ascii_case(nome))
}

/// `true` se há provedor municipal registrado para o IBGE.
pub fn is_municipal(ibge: &str) -> bool {
    resolve(ibge).is_some()
}

/// Para municípios que usam o leiaute nacional (DPS) em endpoint municipal
/// próprio (ex.: Simpliss / Santana de Parnaíba), retorna a URL de POST do
/// ambiente. `None` para municípios ABRASF/próprios ou Padrão Nacional central.
pub fn national_layout_endpoint(ibge: &str, producao: bool) -> Option<&'static str> {
    match (ibge, resolve_municipio(ibge)) {
        ("3547304", Some(DestinoNfse::NacionalMunicipal(_))) => Some(if producao {
            crate::providers::Simpliss::ENDPOINTS.producao
        } else {
            crate::providers::Simpliss::ENDPOINTS.homologacao
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn resolve_provedores_tier_1() {
        // São Paulo
        assert_eq!(super::resolve("3550308").unwrap().nome(), "SAOPAULO");
        // ISSNet (ABRASF 2.04)
        for ibge in ["5300108", "5208707", "1600303", "3543402"] {
            assert_eq!(super::resolve(ibge).unwrap().nome(), "ISSNet", "{ibge}");
        }
        // Giss (ABRASF 2.04 com Dividir100 — corrigindo Caraguatatuba e Guarulhos)
        for ibge in ["2704302", "3518800", "3547809", "3513801"] {
            assert_eq!(super::resolve(ibge).unwrap().nome(), "Giss", "{ibge}");
        }
        // DSF (ABRASF 2.03)
        for ibge in [
            "3552205", "1501402", "3509502", "5002704", "2211001", "2507507",
        ] {
            assert_eq!(super::resolve(ibge).unwrap().nome(), "DSF", "{ibge}");
        }
        // WebISS (ABRASF 2.02)
        for ibge in ["2800308", "1721000"] {
            assert_eq!(super::resolve(ibge).unwrap().nome(), "WebISS", "{ibge}");
        }
        // Simpliss (DPS Nacional-Municipal + ABRASF 2.03)
        for ibge in ["3547304", "3541406"] {
            assert_eq!(super::resolve(ibge).unwrap().nome(), "Simpliss", "{ibge}");
        }
        // Rio de Janeiro é Padrão Nacional → sem provedor municipal.
        assert!(super::resolve("3304557").is_none());
        assert!(super::national_layout_endpoint("3547304", true).is_some());
        assert!(super::national_layout_endpoint("3550308", true).is_none());
    }
}
