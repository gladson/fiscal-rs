//! Dados fictícios usados em mais de um teste.
#![allow(dead_code)]

use fiscal_core::types::CertificateData;
use fiscal_crypto::certificate::{load_certificate, sign_dps_xml, sign_nfse_evento_xml};
use fiscal_nfse::evento_102::{DetalheEvento, PedidoEvento, build_evento_xml};
use fiscal_nfse::nfse_102::*;

pub const CHAVE: &str = "35503082212345678000190000000000000126121234567890";
pub const CHAVE_COM_LETRAS: &str = "35503082212ABC345000190000000000000126121234567A90";
pub const ID_DPS: &str = "DPS355030821234567800019000001000000000000001";

/// Certificado de teste do repositório, usado só para assinar.
pub fn assinante() -> CertificateData {
    let pfx = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/certs/novo_cert_cnpj_06157250000116_senha_minhasenha.pfx"
    ))
    .unwrap();
    load_certificate(&pfx, "minhasenha").unwrap()
}

pub fn dps() -> DpsBuildData {
    DpsBuildData {
        ide: IdeDps {
            tp_amb: "2".into(),
            dh_emi: "2026-12-20T10:00:00-03:00".parse().unwrap(),
            ver_aplic: "teste-1.0".into(),
            serie: "1".into(),
            n_dps: 1,
            d_compet: "2026-12-20".into(),
            tp_emit: "1".into(),
            fin_nfse: "0".into(),
            c_loc_emi: "3550308".into(),
            c_motivo_emis_ti: None,
        },
        prest: Prestador {
            doc: Documento::Cnpj("12345678000190".into()),
            im: None,
            x_nome: Some("PRESTADOR FICTÍCIO".into()),
            end: None,
            fone: None,
            email: None,
            reg_trib: RegTrib {
                op_simp_nac: "1".into(),
                reg_ap_trib_sn: None,
                reg_esp_trib: "0".into(),
            },
        },
        toma: None,
        ind_dest: "0".into(),
        dest: None,
        interm: None,
        serv: Servico {
            c_loc_prestacao: Some("3550308".into()),
            c_pais_prestacao: None,
            c_trib_nac: "010101".into(),
            c_trib_mun: None,
            c_nbs: None,
            c_int_contrib: None,
            x_desc_serv: "Serviço de teste".into(),
            ..Default::default()
        },
        valores: Valores {
            v_serv: "100.00".into(),
            trib: Some(Tributacao {
                trib_mun: TribMun {
                    trib_issqn: "1".into(),
                    tp_ret_issqn: "1".into(),
                    p_aliq: Some("5.00".into()),
                    ..Default::default()
                },
                trib_fed: None,
                ind_tot_trib: "0".into(),
                tot_trib: None,
            }),
            ..Default::default()
        },
        ibscbs: None,
    }
}

pub fn dps_assinada(dados: &DpsBuildData) -> String {
    let c = assinante();
    sign_dps_xml(
        &build_dps_xml(dados).unwrap(),
        &c.private_key,
        &c.certificate,
    )
    .unwrap()
}

pub fn pedido(detalhe: DetalheEvento) -> PedidoEvento {
    PedidoEvento {
        tp_amb: "2".into(),
        ver_aplic: "teste-1.0".into(),
        dh_evento: "2026-12-21T11:00:00-03:00".parse().unwrap(),
        autor: Documento::Cnpj("12345678000190".into()),
        ch_nfse: CHAVE.into(),
        detalhe,
    }
}

pub fn cancelamento() -> DetalheEvento {
    DetalheEvento::Cancelamento {
        c_motivo: "2".into(),
        x_motivo: "Serviço não prestado".into(),
    }
}

pub fn evento_assinado(pedido: &PedidoEvento) -> String {
    let c = assinante();
    sign_nfse_evento_xml(
        &build_evento_xml(pedido).unwrap(),
        &c.private_key,
        &c.certificate,
    )
    .unwrap()
}
