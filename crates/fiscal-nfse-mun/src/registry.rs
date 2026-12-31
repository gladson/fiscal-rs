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

    #[tokio::test]
    async fn capabilities_coerentes_com_operacoes_implementadas_em_todos_provedores() {
        use crate::error::MunError;
        use crate::model::{
            Ambiente, CancelInput, ConsultaFaixaInput, ConsultaLinkInput, ConsultaPeriodoInput,
            ConsultaRpsInput, EmitInput, Emitente, LinkParams, LoteInput, Rps, Servico,
            SubstituirInput, TipoConsultaPeriodo, Tomador,
        };
        use crate::provider::ProviderCtx;

        let is_nao_implementado = |e: &MunError| matches!(e, MunError::NaoImplementado(_));

        // Contexto propositalmente sem município, endpoint nem PFX válido para
        // garantir falha de validação/transporte local (sem qualquer acesso à rede)
        // sempre que a operação estiver implementada.
        let ctx = ProviderCtx::novo(Ambiente::Homologacao, Vec::new(), "");

        let emitente = Emitente {
            cnpj: "06157250000116".into(),
            im: Some("123456".into()),
            razao_social: "Empresa Teste".into(),
            c_mun: String::new(),
            uf: "SP".into(),
            endereco: None,
            optante_simples: true,
        };
        let rps = Rps {
            numero: 1,
            serie: "1".into(),
            tipo: 1,
            data_emissao: "2026-06-15".into(),
            competencia: Some("2026-06-15".into()),
            tomador: Tomador {
                doc: Some("11222333000181".into()),
                razao_social: Some("Tomador Teste".into()),
                ..Default::default()
            },
            servico: Servico {
                valor_centavos: 10_000,
                aliquota_iss: Some("2.00".into()),
                item_lista_servico: "01.07".into(),
                cod_tributacao_municipio: Some("010700".into()),
                discriminacao: "Teste de consistencia de capacidades".into(),
                exigibilidade_iss: Some(1),
                ..Default::default()
            },
            natureza_operacao: Some("1".into()),
            ..Default::default()
        };
        let emit_input = EmitInput {
            emitente: emitente.clone(),
            rps: rps.clone(),
        };
        let lote_sinc = LoteInput {
            numero_lote: 1,
            emitente: emitente.clone(),
            rps: vec![rps.clone()],
            modo_sincrono: true,
        };
        let lote_assinc = LoteInput {
            numero_lote: 1,
            emitente: emitente.clone(),
            rps: vec![rps.clone()],
            modo_sincrono: false,
        };
        let cancel_input = CancelInput {
            numero_nfse: "123".into(),
            codigo_verificacao: Some("ABCD".into()),
            motivo: "Erro na emissao".into(),
            codigo_motivo: Some("1".into()),
        };
        let subst_input = SubstituirInput {
            cancelamento: cancel_input.clone(),
            rps_substituto: emit_input.clone(),
        };
        let rps_input = ConsultaRpsInput {
            numero: 1,
            serie: "1".into(),
            tipo: 1,
        };
        let faixa_input = ConsultaFaixaInput {
            numero_inicial: 1,
            numero_final: Some(10),
            pagina: 1,
        };
        let periodo_input = ConsultaPeriodoInput {
            data_inicial: "2026-06-01".into(),
            data_final: "2026-06-30".into(),
            pagina: 1,
            tipo_servico: TipoConsultaPeriodo::Prestado,
        };
        let link_input = ConsultaLinkInput {
            numero_nfse: "123".into(),
            codigo_verificacao: Some("ABCD".into()),
            serie_rps: Some("1".into()),
            numero_rps: Some(1),
        };

        for &prov in super::ALL {
            let nome = prov.nome();
            let caps = prov.capabilities();

            // 1. Emissão unitária
            let err = prov
                .emitir(&emit_input, &ctx)
                .await
                .expect_err("emitir sem configuração válida deve falhar localmente");
            assert_eq!(
                is_nao_implementado(&err),
                !caps.emitir_unitario,
                "{nome}: emitir_unitario={} divergiu de emitir() -> {err:?}",
                caps.emitir_unitario
            );

            // 2. Emissão em lote (síncrono e assíncrono)
            if !caps.emitir_lote_sincrono && !caps.emitir_lote_assincrono {
                let err_s = prov
                    .emitir_lote(&lote_sinc, &ctx)
                    .await
                    .expect_err("emitir_lote síncrono sem suporte deve falhar");
                assert!(
                    is_nao_implementado(&err_s),
                    "{nome}: capabilities declara sem lote, mas emitir_lote(síncrono) retornou {err_s:?}"
                );
                let err_a = prov
                    .emitir_lote(&lote_assinc, &ctx)
                    .await
                    .expect_err("emitir_lote assíncrono sem suporte deve falhar");
                assert!(
                    is_nao_implementado(&err_a),
                    "{nome}: capabilities declara sem lote, mas emitir_lote(assíncrono) retornou {err_a:?}"
                );
            } else {
                if caps.emitir_lote_sincrono {
                    let err = prov
                        .emitir_lote(&lote_sinc, &ctx)
                        .await
                        .expect_err("emitir_lote síncrono sem configuração deve falhar localmente");
                    assert!(
                        !is_nao_implementado(&err),
                        "{nome}: emitir_lote_sincrono=true mas emitir_lote retornou NaoImplementado"
                    );
                }
                if caps.emitir_lote_assincrono {
                    let err = prov.emitir_lote(&lote_assinc, &ctx).await.expect_err(
                        "emitir_lote assíncrono sem configuração deve falhar localmente",
                    );
                    assert!(
                        !is_nao_implementado(&err),
                        "{nome}: emitir_lote_assincrono=true mas emitir_lote retornou NaoImplementado"
                    );
                }
            }

            // 3. Cancelamento
            let err = prov
                .cancelar(&cancel_input, &ctx)
                .await
                .expect_err("cancelar sem configuração deve falhar localmente");
            assert_eq!(
                is_nao_implementado(&err),
                !caps.cancelar,
                "{nome}: cancelar={} divergiu de cancelar() -> {err:?}",
                caps.cancelar
            );

            // 4. Substituição
            let err = prov
                .substituir(&subst_input, &ctx)
                .await
                .expect_err("substituir sem configuração deve falhar localmente");
            assert_eq!(
                is_nao_implementado(&err),
                !caps.substituir,
                "{nome}: substituir={} divergiu de substituir() -> {err:?}",
                caps.substituir
            );

            // 5. Consulta por número
            let err = prov
                .consultar("123", &ctx)
                .await
                .expect_err("consultar sem configuração deve falhar localmente");
            assert_eq!(
                is_nao_implementado(&err),
                !caps.consultar_por_numero,
                "{nome}: consultar_por_numero={} divergiu de consultar() -> {err:?}",
                caps.consultar_por_numero
            );

            // 6. Consulta de lote
            let err = prov
                .consultar_lote("PROT-1", &ctx)
                .await
                .expect_err("consultar_lote sem configuração deve falhar localmente");
            assert_eq!(
                is_nao_implementado(&err),
                !caps.consultar_lote,
                "{nome}: consultar_lote={} divergiu de consultar_lote() -> {err:?}",
                caps.consultar_lote
            );

            // 7. Consulta de situação do lote
            let err = prov
                .consultar_situacao_lote("PROT-1", &ctx)
                .await
                .expect_err("consultar_situacao_lote sem configuração deve falhar localmente");
            assert_eq!(
                is_nao_implementado(&err),
                !caps.consultar_situacao_lote,
                "{nome}: consultar_situacao_lote={} divergiu de consultar_situacao_lote() -> {err:?}",
                caps.consultar_situacao_lote
            );

            // 8. Consulta por RPS
            let err = prov
                .consultar_por_rps(&rps_input, &ctx)
                .await
                .expect_err("consultar_por_rps sem configuração deve falhar localmente");
            assert_eq!(
                is_nao_implementado(&err),
                !caps.consultar_por_rps,
                "{nome}: consultar_por_rps={} divergiu de consultar_por_rps() -> {err:?}",
                caps.consultar_por_rps
            );

            // 9. Consulta por faixa
            let err = prov
                .consultar_por_faixa(&faixa_input, &ctx)
                .await
                .expect_err("consultar_por_faixa sem configuração deve falhar localmente");
            assert_eq!(
                is_nao_implementado(&err),
                !caps.consultar_por_faixa,
                "{nome}: consultar_por_faixa={} divergiu de consultar_por_faixa() -> {err:?}",
                caps.consultar_por_faixa
            );

            // 10. Consulta por período
            let err = prov
                .consultar_por_periodo(&periodo_input, &ctx)
                .await
                .expect_err("consultar_por_periodo sem configuração deve falhar localmente");
            assert_eq!(
                is_nao_implementado(&err),
                !caps.consultar_por_periodo,
                "{nome}: consultar_por_periodo={} divergiu de consultar_por_periodo() -> {err:?}",
                caps.consultar_por_periodo
            );

            // 11. Geração determinística de link
            let ibge_ref = prov.municipios().first().copied().unwrap_or("3550308");
            let link_params = LinkParams {
                numero_nfse: "123".into(),
                codigo_verificacao: Some("ABCD1234".into()),
                cnpj_prestador: "06157250000116".into(),
                inscricao_municipal: Some("12345678".into()),
                codigo_municipio: ibge_ref.into(),
            };
            assert_eq!(
                prov.gerar_link(&link_params).is_some(),
                caps.gerar_link,
                "{nome}: gerar_link={} divergiu de gerar_link()",
                caps.gerar_link
            );

            // 12. Consulta remota de link
            let err = prov
                .consultar_link(&link_input, &ctx)
                .await
                .expect_err("consultar_link sem configuração deve falhar localmente");
            assert_eq!(
                is_nao_implementado(&err),
                !caps.consultar_link,
                "{nome}: consultar_link={} divergiu de consultar_link() -> {err:?}",
                caps.consultar_link
            );
        }

        // Confirma explicitamente o alinhamento de São Paulo.
        let sp_caps = super::resolve("3550308")
            .expect("São Paulo deve estar registrado")
            .capabilities();
        assert!(!sp_caps.emitir_lote_sincrono);
        assert!(!sp_caps.emitir_lote_assincrono);
    }
}
