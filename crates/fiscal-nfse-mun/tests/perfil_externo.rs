//! Perfil ABRASF criado fora do crate: `AbrasfProfile` e `SoapStyle` são `#[non_exhaustive]`,
//! então aqui só vale o que a API pública permite.

use fiscal_nfse_mun::abrasf::transport::montar_envelope_soap;
use fiscal_nfse_mun::abrasf::{
    AbrasfProfile, AssinaturaRegras, FormatoDataAbrasf, NomesOperacao, SignatureAlgorithm,
    SoapStyle, SoapVersion, VersaoAbrasf,
};
use fiscal_nfse_mun::model::LinkParams;

/// Também vale em `const`, para quem declara o perfil como constante.
const PERFIL: AbrasfProfile = AbrasfProfile::novo(VersaoAbrasf::V2_04)
    .com_soap_style(SoapStyle::LiteralInline)
    .com_soap_version(SoapVersion::Soap12)
    .com_soap_action("urn:exemplo#{op}")
    .com_nomes_operacao(NomesOperacao::InicialMinuscula)
    .com_namespace_servico("urn:exemplo:servico")
    .com_namespace_xml("urn:exemplo:xml")
    .com_namespace_qualificado(true)
    .com_assinatura(AssinaturaRegras {
        assinar_rps: true,
        assinar_lote: false,
        assinar_cancelamento: true,
        assinar_substituicao: false,
        algoritmo: SignatureAlgorithm::Sha256,
    })
    .com_aliquota_dividir_100(true)
    .com_formato_data(FormatoDataAbrasf::DataHora)
    .com_link_template("https://nfse.exemplo.gov.br/{ibge}/{numero}");

#[test]
fn novo_devolve_o_preset_da_versao() {
    for (versao, preset) in [
        (VersaoAbrasf::V1_00, AbrasfProfile::v1_00()),
        (VersaoAbrasf::V2_00, AbrasfProfile::v2_00()),
        (VersaoAbrasf::V2_01, AbrasfProfile::v2_01()),
        (VersaoAbrasf::V2_02, AbrasfProfile::v2_02()),
        (VersaoAbrasf::V2_03, AbrasfProfile::v2_03()),
        (VersaoAbrasf::V2_04, AbrasfProfile::v2_04()),
    ] {
        assert_eq!(AbrasfProfile::novo(versao), preset);
        assert_eq!(preset.versao, versao);
    }
}

#[test]
fn cada_metodo_troca_so_o_seu_campo() {
    assert_eq!(PERFIL.versao, VersaoAbrasf::V2_04);
    assert_eq!(PERFIL.soap_style, SoapStyle::LiteralInline);
    assert_eq!(PERFIL.soap_version, SoapVersion::Soap12);
    assert_eq!(PERFIL.soap_action_template, "urn:exemplo#{op}");
    assert_eq!(PERFIL.nomes_operacao, NomesOperacao::InicialMinuscula);
    assert_eq!(PERFIL.namespace_servico, "urn:exemplo:servico");
    assert_eq!(PERFIL.namespace_xml, "urn:exemplo:xml");
    let (qualificado, assina_lote, divide) = (
        PERFIL.namespace_qualificado,
        PERFIL.assinatura.assinar_lote,
        PERFIL.aliquota_dividir_100,
    );
    assert_eq!((qualificado, assina_lote, divide), (true, false, true));
    assert_eq!(PERFIL.assinatura.algoritmo, SignatureAlgorithm::Sha256);
    assert_eq!(PERFIL.formato_data, FormatoDataAbrasf::DataHora);
    assert_eq!(
        PERFIL.link_template,
        Some("https://nfse.exemplo.gov.br/{ibge}/{numero}")
    );
}

#[test]
fn motor_usa_o_perfil_criado_fora_do_crate() {
    let envelope = montar_envelope_soap("GerarNfse", "<GerarNfseEnvio/>", &PERFIL).unwrap();
    assert!(envelope.contains("xmlns:soapenv=\"http://www.w3.org/2003/05/soap-envelope\""));
    assert!(envelope.contains("xmlns:nfse=\"urn:exemplo:servico\""));
    assert!(envelope.contains("<nfse:gerarNfse><GerarNfseEnvio/></nfse:gerarNfse>"));
    assert_eq!(PERFIL.soap_action("GerarNfse"), "urn:exemplo#gerarNfse");
    assert_eq!(PERFIL.formatar_aliquota("2.00").unwrap(), "0.0200");
    let link = PERFIL.gerar_link(&LinkParams {
        numero_nfse: "15".into(),
        codigo_verificacao: None,
        cnpj_prestador: "06157250000116".into(),
        inscricao_municipal: None,
        codigo_municipio: "3100104".into(),
    });
    assert_eq!(
        link.as_deref(),
        Some("https://nfse.exemplo.gov.br/3100104/15")
    );
}

#[test]
fn campos_publicos_continuam_legiveis_e_alteraveis() {
    let mut perfil = AbrasfProfile::novo(VersaoAbrasf::V2_02);
    perfil.soap_action_template = "";
    let estilo = match perfil.soap_style {
        SoapStyle::CabecDadosEscapado => "cabeçalho e dados",
        SoapStyle::LiteralInline => "inline",
        _ => "outro",
    };
    assert_eq!(estilo, "cabeçalho e dados");
    assert_eq!(perfil.soap_action("GerarNfse"), "");
}
