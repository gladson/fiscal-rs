//! Dados sintéticos e validação com o XSD oficial, para os testes de integração.
#![allow(dead_code)]

use fiscal_core::newtypes::{Cents, Rate};
use fiscal_nfse_via::nota::*;
use fiscal_nfse_via::{ChaveAcesso, build_nfse_via_xml};
use fiscal_xsd::XsdSchema;

macro_rules! pacote {
    ($($arquivo:literal),+ $(,)?) => {
        &[$(($arquivo, include_bytes!(concat!("../../schemas/nfse_via_101/", $arquivo)) as &[u8])),+]
    };
}

pub const PACOTE: &[(&str, &[u8])] = pacote![
    "EventoVia_v1.01.xsd",
    "NFSeVia_v1.01.xsd",
    "ProcEventoVia_v1.01.xsd",
    "ProcNFSeVia_v1.01.xsd",
    "tiposComplexos_v1.01.xsd",
    "tiposEventos_v1.01.xsd",
    "tiposSimples_v1.01.xsd",
    "xmldsig-core-schema_v1.00.xsd",
];

pub static XSD_NOTA: XsdSchema = XsdSchema::new("via-nota", PACOTE, "NFSeVia_v1.01.xsd");
pub static XSD_EVENTO: XsdSchema = XsdSchema::new("via-evento", PACOTE, "EventoVia_v1.01.xsd");

/// Nota fictícia: nenhum dado é de uma concessionária ou de uma passagem real.
pub fn nota() -> NfseVia {
    NfseVia {
        tp_amb: Ambiente::Homologacao,
        ver_aplic: "teste-1.0".into(),
        c_stat: Situacao::Gerada,
        dh_emi: "2026-12-27T10:05:00-03:00".parse().unwrap(),
        dh_compet: "2026-12-27T10:00:00-03:00".parse().unwrap(),
        subst: None,
        fornec: Fornecedor {
            cnpj: "11222333000181".parse().unwrap(),
            x_nome: Some("CONCESSIONÁRIA FICTÍCIA S.A.".into()),
            c_mun: "3106200".into(),
        },
        serv: Servico {
            c_loc_oper: "0000100".into(),
            x_loc_oper: "TRECHO DE TESTE".into(),
            c_praca_emi: "0000001".into(),
            x_praca_emi: "PRAÇA DE TESTE".into(),
            km_praca_emi: Quilometro(10_500_000),
            c_loc_emi: "3106200".into(),
            x_loc_emi: "BELO HORIZONTE".into(),
            n_nfse_via: 1,
            serie: "001".into(),
            expl_via: ExploracaoVia {
                categ_veic: CategoriaVeiculo::Categoria01,
                sentido: 90,
                placa: "ABC1D23".into(),
                cod_acesso_ped: "ACESSO00000000001".into(),
                mod_passagem: ModalidadePassagem::FluxoLivre,
                cod_contrato: "0001".into(),
                x_inf_comp: None,
            },
        },
        valores: Valores {
            v_serv: Cents(3000),
            mod_pagamento: ModalidadePagamento::Debito,
            v_desc_incond: None,
            v_desc_cond: None,
            issqn: Issqn {
                v_bc: Cents(3000),
                p_aliq: Rate(175),
                v_issqn: Cents(53),
            },
            piscofins: None,
            ibscbs: Some(IbsCbs {
                v_bc: Cents(2947),
                v_liq: Cents(2947),
                v_tot_nf: Cents(2977),
                v_ibs_tot: Cents(3),
                p_aliq_efet_uf: Rate(10),
                v_ibs_uf: Cents(3),
                p_aliq_efet_mun: Rate(0),
                v_ibs_mun: Cents(0),
                p_aliq_cbs: Rate(90),
                v_cbs: Cents(27),
            }),
        },
    }
}

pub fn chave(nota: &NfseVia) -> ChaveAcesso {
    nota.componentes_chave(1, 1_234_567)
        .unwrap()
        .gerar()
        .unwrap()
}

pub fn xml(nota: &NfseVia) -> String {
    build_nfse_via_xml(nota, &chave(nota)).unwrap()
}

/// Acrescenta uma assinatura **fictícia**, que só tem a estrutura exigida pelo
/// XSD. Ela não confere com o documento.
pub fn com_assinatura_ficticia(xml: &str) -> String {
    let id = xml.split(" id=\"").nth(1).unwrap().split('"').next();
    let c14n = "http://www.w3.org/TR/2001/REC-xml-c14n-20010315";
    let dsig = "http://www.w3.org/2000/09/xmldsig#";
    let assinatura = format!(
        concat!(
            r#"<Signature xmlns="{dsig}"><SignedInfo><CanonicalizationMethod Algorithm="{c14n}"/>"#,
            r#"<SignatureMethod Algorithm="{dsig}rsa-sha1"/><Reference URI="{hash}{id}"><Transforms>"#,
            r#"<Transform Algorithm="{dsig}enveloped-signature"/><Transform Algorithm="{c14n}"/>"#,
            r#"</Transforms><DigestMethod Algorithm="{dsig}sha1"/>"#,
            r#"<DigestValue>AAAAAAAAAAAAAAAAAAAAAAAAAAA=</DigestValue></Reference></SignedInfo>"#,
            r#"<SignatureValue>AAAA</SignatureValue><KeyInfo><X509Data>"#,
            r#"<X509Certificate>AAAA</X509Certificate></X509Data></KeyInfo></Signature>"#
        ),
        dsig = dsig,
        c14n = c14n,
        hash = '#',
        id = id.unwrap(),
    );
    let fim = xml.rfind("</").unwrap();
    format!("{}{assinatura}{}", &xml[..fim], &xml[fim..])
}
