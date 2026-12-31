//! Roteamento: código IBGE do município → provedor municipal registrado.

#![cfg(feature = "client")]

use crate::catalog::{DestinoNfse, resolve_municipio};
use crate::provider::MunicipalProvider;
use crate::providers::tier2::{BETHA, ELOTECH, FIORILLI, PRONIM, PRONIM_202, SINTESE, TRIBUTUS};
use crate::providers::{
    DSF, EL, GINFES, GISS, IPM, ISS_SALVADOR, ISSNET, SAOPAULO, SIMPLISS, WEBISS,
};

/// Todos os provedores municipais registrados (Tier 1, Tier 2 e Tier 3).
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
    // Tier 3
    &IPM,
    &EL,
    &ISS_SALVADOR,
    &GINFES,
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

    #[test]
    fn resolve_provedores_tier_3() {
        for ibge in ["4104808", "4214805", "4218202"] {
            assert_eq!(super::resolve(ibge).unwrap().nome(), "IPM", "{ibge}");
        }
        assert_eq!(super::resolve("1100205").unwrap().nome(), "EL");
        assert_eq!(super::resolve("2927408").unwrap().nome(), "ISSSalvador");
        assert_eq!(super::resolve("3548708").unwrap().nome(), "GINFES");

        assert_eq!(super::resolve_por_nome("ipm").unwrap().nome(), "IPM");
        assert_eq!(super::resolve_por_nome("el").unwrap().nome(), "EL");
        assert_eq!(
            super::resolve_por_nome("isssalvador").unwrap().nome(),
            "ISSSalvador"
        );
        assert_eq!(super::resolve_por_nome("ginfes").unwrap().nome(), "GINFES");

        // Garante que Guarulhos (Tier 1) não foi sobrescrito por GINFES.
        assert_eq!(super::resolve("3518800").unwrap().nome(), "Giss");
    }

    #[test]
    fn ibges_unicos_no_catalogo_e_resolvem_para_provedor_unico_entre_tiers() {
        use std::collections::HashSet;

        use crate::catalog::{DestinoNfse, listar_municipios_mapeados};

        let lista = listar_municipios_mapeados();
        let mut vistos_catalogo = HashSet::new();
        for item in &lista {
            assert!(
                vistos_catalogo.insert(item.ibge.as_str()),
                "IBGE duplicado no catálogo: {}",
                item.ibge
            );
            let matches: Vec<&str> = super::ALL
                .iter()
                .filter(|p| p.municipios().contains(&item.ibge.as_str()))
                .map(|p| p.nome())
                .collect();
            match &item.destino {
                DestinoNfse::PadraoNacional => {
                    assert!(
                        matches.is_empty(),
                        "IBGE {} (Padrão Nacional) não pode ter provedor municipal em ALL: {matches:?}",
                        item.ibge
                    );
                }
                DestinoNfse::Municipal(b) => {
                    assert_eq!(
                        matches,
                        vec![b.provedor.as_str()],
                        "IBGE {} deve resolver para um único provedor {} em ALL, veio: {matches:?}",
                        item.ibge,
                        b.provedor
                    );
                }
                DestinoNfse::NacionalMunicipal(b) => {
                    assert_eq!(
                        matches,
                        vec![b.provedor.as_str()],
                        "IBGE {} (NacionalMunicipal) deve resolver para um único provedor {} em ALL, veio: {matches:?}",
                        item.ibge,
                        b.provedor
                    );
                }
            }
        }

        // Também garante que nenhum IBGE aparece em mais de um provedor de ALL (Tiers 1, 2 e 3).
        let mut vistos_provedores = HashSet::new();
        for prov in super::ALL {
            for &ibge in prov.municipios() {
                assert!(
                    vistos_provedores.insert(ibge),
                    "IBGE {ibge} aparece em mais de um provedor em ALL (colisão em {})",
                    prov.nome()
                );
            }
        }
    }
}
