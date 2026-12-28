mod comum;

use std::sync::LazyLock;

use comum::*;
use fiscal_nfse_via::evento::*;
use fiscal_nfse_via::nota::Ambiente;
use fiscal_nfse_via::{ViaError, build_evento_via_xml};
use fiscal_xsd::XsdSchema;
use fiscal_xsd::schemas::{NFSE_VIA_ARQUIVOS, nfse_via_evento};

const MOTIVO: &str = "Serviço não prestado ao usuário";

/// XSD **derivado, só para teste**: o pacote oficial sem as âncoras `^` e `$`
/// dos padrões da manifestação. Todo o resto é igual ao oficial.
static XSD_SEM_ANCORAS: LazyLock<XsdSchema> = LazyLock::new(|| {
    const ARQUIVO: &str = "tiposEventos_v1.01.xsd";
    let arquivos: Vec<(&'static str, &'static [u8])> = NFSE_VIA_ARQUIVOS
        .iter()
        .map(|&(nome, bytes)| {
            if nome != ARQUIVO {
                return (nome, bytes);
            }
            let mut texto = String::from_utf8(bytes.to_vec()).unwrap();
            for (de, para) in [
                (
                    "\"^([0-9]{11}|[A-Z0-9]{12}[0-9]{2})$\"",
                    "\"([0-9]{11}|[A-Z0-9]{12}[0-9]{2})\"",
                ),
                (
                    "\"^[^&lt;&gt;&amp;&quot;']{2,60}$\"",
                    "\"[^&lt;&gt;&amp;&quot;']{2,60}\"",
                ),
            ] {
                assert_eq!(texto.matches(de).count(), 2, "o pacote oficial mudou");
                texto = texto.replace(de, para);
            }
            (nome, &*texto.into_bytes().leak())
        })
        .collect();
    XsdSchema::new(
        "via-evento-derivado",
        arquivos.leak(),
        "EventoVia_v1.01.xsd",
    )
});

fn evento(detalhe: DetalheEvento) -> EventoVia {
    EventoVia {
        tp_amb: Ambiente::Homologacao,
        ver_aplic: "teste-1.0".into(),
        dh_evento: "2026-12-27T11:00:00-03:00".parse().unwrap(),
        ch_nfse_via: chave(&nota()),
        detalhe,
    }
}

fn cancelamento(motivo: &str) -> EventoVia {
    evento(DetalheEvento::Cancelamento {
        x_motivo: motivo.into(),
    })
}

fn substituicao(x_motivo: Option<&str>) -> EventoVia {
    let mut substituta = nota();
    substituta.serv.n_nfse_via = 2;
    evento(DetalheEvento::CancelamentoPorSubstituicao {
        x_motivo: x_motivo.map(Into::into),
        ch_substituta: chave(&substituta),
    })
}

fn cpf() -> DocumentoAdquirente {
    DocumentoAdquirente::Cpf("12345678909".parse().unwrap())
}

fn adquirente(documento: DocumentoAdquirente, nome: &str) -> Adquirente {
    Adquirente {
        documento,
        x_razao_social: nome.into(),
    }
}

fn aceite(documento: DocumentoAdquirente, nome: &str) -> EventoVia {
    evento(DetalheEvento::ManifestacaoAceite {
        adquirente: adquirente(documento, nome),
    })
}

fn rejeicao(motivo: MotivoRejeicao, texto: Option<&str>) -> EventoVia {
    evento(DetalheEvento::ManifestacaoRejeicao {
        adquirente: adquirente(cpf(), "FULANO DE TESTE"),
        c_cod_motivo_rejeicao: motivo,
        x_motivo_rejeita: texto.map(Into::into),
    })
}

fn assinado(evento: &EventoVia) -> String {
    com_assinatura_ficticia(&build_evento_via_xml(evento).unwrap())
}

fn campo_recusado(evento: &EventoVia) -> &'static str {
    match build_evento_via_xml(evento) {
        Err(ViaError::EntradaInvalida { campo, .. }) => campo,
        outro => panic!("esperada recusa, veio {outro:?}"),
    }
}

#[test]
fn cancelamento_e_substituicao_passam_no_xsd_oficial() {
    for (e, codigo) in [
        (cancelamento(MOTIVO), "101101"),
        (substituicao(None), "105102"),
        (substituicao(Some(MOTIVO)), "105102"),
    ] {
        let xml = assinado(&e);
        assert_eq!(nfse_via_evento().validate(&xml), Ok(()), "{xml}");
        let id = format!("<infEventoVia id=\"EVT{}{codigo}001\">", e.ch_nfse_via);
        assert!(xml.contains(&id), "{xml}");
        assert!(xml.contains(&format!("<nSeqEvento>001</nSeqEvento><e{codigo}>")));
    }
}

#[test]
fn xsd_oficial_recusa_eventos_fora_do_leiaute() {
    let valido = assinado(&cancelamento(MOTIVO));
    for (de, para) in [
        ("infEventoVia", "infEvento"),
        (" id=\"EVT", " Id=\"EVT"),
        ("<cMotivo>2<", "<cMotivo>1<"),
        ("versao=\"1.01\"", "versao=\"1.00\""),
    ] {
        let alterado = valido.replace(de, para);
        assert_ne!(alterado, valido);
        assert!(
            nfse_via_evento().validate(&alterado).is_err(),
            "aceitou {para}"
        );
    }
}

#[test]
fn motivo_e_chave_do_cancelamento_sao_conferidos() {
    assert_eq!(campo_recusado(&cancelamento("curto")), "xMotivo");
    assert_eq!(campo_recusado(&cancelamento(&"x".repeat(256))), "xMotivo");
    assert_eq!(campo_recusado(&substituicao(Some("curto"))), "xMotivo");

    let mut e = cancelamento(MOTIVO);
    e.ver_aplic = String::new();
    assert_eq!(campo_recusado(&e), "verAplic");
    let mut e = cancelamento(MOTIVO);
    e.dh_evento = "2026-12-27T11:00:00-12:00".parse().unwrap();
    assert_eq!(campo_recusado(&e), "dhEvento");

    let mesma_nota = evento(DetalheEvento::CancelamentoPorSubstituicao {
        x_motivo: None,
        ch_substituta: chave(&nota()),
    });
    assert_eq!(campo_recusado(&mesma_nota), "chSubstituta");
}

/// Se este teste falhar porque o XSD passou a aceitar, o pacote foi corrigido:
/// remova o XSD derivado e use o oficial.
#[test]
fn manifestacao_so_passa_no_xsd_sem_as_ancoras() {
    let cnpj = DocumentoAdquirente::Cnpj("12ABC34501DE35".parse().unwrap());
    for e in [
        aceite(cpf(), "FULANO DE TESTE"),
        aceite(cnpj, "TRANSPORTADORA FICTÍCIA S.A."),
        rejeicao(MotivoRejeicao::Placa, None),
        rejeicao(MotivoRejeicao::Outros, Some("Veículo vendido antes")),
    ] {
        let xml = assinado(&e);
        assert_eq!(XSD_SEM_ANCORAS.validate(&xml), Ok(()), "{xml}");

        let erros = nfse_via_evento().validate(&xml).unwrap_err();
        assert!(!erros.is_empty());
        for erro in erros {
            assert!(
                erro.contains("CNPJCPF") || erro.contains("xRazaoSocial"),
                "recusa por outro motivo: {erro}"
            );
        }
    }
}

#[test]
fn xsd_derivado_continua_recusando_o_que_esta_fora_do_leiaute() {
    let valido = assinado(&rejeicao(MotivoRejeicao::Placa, None));
    for (de, para) in [
        ("cCodMotivoRejeicao", "cMotivo"),
        ("<cCodMotivoRejeicao>5<", "<cCodMotivoRejeicao>9<"),
        ("<CNPJCPF>12345678909<", "<CNPJCPF>123.456.789-09<"),
        ("FULANO DE TESTE", "FULANO 'TESTE'"),
    ] {
        let alterado = valido.replace(de, para);
        assert_ne!(alterado, valido);
        assert!(
            XSD_SEM_ANCORAS.validate(&alterado).is_err(),
            "aceitou {para}"
        );
    }
}

#[test]
fn dados_da_manifestacao_sao_conferidos() {
    for nome in ["A", "FULANO & CIA", "D'ÁVILA", " FULANO"] {
        assert_eq!(campo_recusado(&aceite(cpf(), nome)), "xRazaoSocial");
    }
    for e in [
        rejeicao(MotivoRejeicao::Placa, Some("Veículo vendido antes")),
        rejeicao(MotivoRejeicao::Outros, Some("curto")),
        rejeicao(MotivoRejeicao::Outros, Some(&"x".repeat(56))),
    ] {
        assert_eq!(campo_recusado(&e), "xMotivoRejeita");
    }
    for invalido in ["12345678900", "11111111111", "123.456.789-09", ""] {
        assert!(invalido.parse::<fiscal_nfse_via::Cpf>().is_err());
    }
}

#[test]
fn json_do_evento_preserva_os_dados() {
    let e = rejeicao(MotivoRejeicao::Outros, Some("Veículo vendido antes"));
    let json = serde_json::to_value(&e).unwrap();
    let detalhe = &json["detalhe"]["manifestacao_rejeicao"];
    assert_eq!(detalhe["c_cod_motivo_rejeicao"], "99");
    assert_eq!(detalhe["adquirente"]["documento"]["cpf"], "12345678909");
    assert_eq!(serde_json::from_value::<EventoVia>(json).unwrap(), e);
}
