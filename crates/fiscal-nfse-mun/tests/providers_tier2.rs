//! Testes determinísticos dos provedores ABRASF Tier 2 contra um servidor HTTP local.
//! Nenhuma chamada sai da máquina.

#![cfg(feature = "client")]

mod common;

use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use fiscal_nfse_mun::abrasf::elotech::Requerente;
use fiscal_nfse_mun::error::MunError;
use fiscal_nfse_mun::model::*;
use fiscal_nfse_mun::provider::{CredenciaisProvedor, MunicipalProvider, ProviderCtx};
use fiscal_nfse_mun::registry::{is_municipal, resolve, resolve_por_nome};
use fiscal_nfse_mun::{DestinoNfse, listar_municipios_mapeados, resolve_municipio};

/// Município fora do catálogo, para os testes que instanciam o provedor pelo nome.
const FORA_DO_CATALOGO: &str = "3100104";
const TIER2: [&str; 7] = [
    "Fiorilli",
    "Betha",
    "Pronim",
    "Pronim 2.02",
    "EloTech",
    "Tributus",
    "Sintese",
];
const USUARIO: &str = "usuario-reservado";
const SENHA: &str = "senha-reservada";
const CHAVE: &str = "0123456789abcdef0123456789ABCDEF";

const NOTA: &str = "<CompNfse><Nfse><InfNfse><Numero>501</Numero><CodigoVerificacao>COD-501</CodigoVerificacao></InfNfse></Nfse></CompNfse>";
const REJEICAO: &str = "<ListaMensagemRetorno><MensagemRetorno><Codigo>E160</Codigo><Mensagem>Arquivo em desacordo</Mensagem><Correcao>Revise o XML</Correcao></MensagemRetorno></ListaMensagemRetorno>";

#[derive(Debug, Clone)]
struct Pedido {
    cabecalhos: String,
    corpo: String,
}

impl Pedido {
    fn cabecalho(&self, nome: &str) -> Option<&str> {
        self.cabecalhos
            .lines()
            .filter_map(|l| l.split_once(':'))
            .find(|(k, _)| k.eq_ignore_ascii_case(nome))
            .map(|(_, v)| v.trim())
    }
}

struct Servidor {
    url: String,
    pedidos: Arc<Mutex<Vec<Pedido>>>,
}

impl Servidor {
    fn novo(status: u16, resposta: impl Into<String>) -> Self {
        let resposta = resposta.into();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/ws", listener.local_addr().unwrap());
        let pedidos = Arc::new(Mutex::new(Vec::new()));
        let recebidos = pedidos.clone();
        std::thread::spawn(move || {
            for mut conexao in listener.incoming().flatten() {
                let mut bytes = Vec::new();
                let mut parte = [0u8; 4096];
                while let Ok(n) = conexao.read(&mut parte) {
                    if n == 0 {
                        break;
                    }
                    bytes.extend_from_slice(&parte[..n]);
                    let Some(fim) = bytes.windows(4).position(|w| w == b"\r\n\r\n") else {
                        continue;
                    };
                    let mut pedido = Pedido {
                        cabecalhos: String::from_utf8_lossy(&bytes[..fim]).into_owned(),
                        corpo: String::new(),
                    };
                    let tamanho: usize = pedido
                        .cabecalho("content-length")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0);
                    let corpo = &bytes[fim + 4..];
                    if corpo.len() >= tamanho {
                        pedido.corpo = String::from_utf8_lossy(&corpo[..tamanho]).into_owned();
                        recebidos.lock().unwrap().push(pedido);
                        break;
                    }
                }
                let _ = write!(
                    conexao,
                    "HTTP/1.1 {status} X\r\nContent-Type: text/xml; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resposta}",
                    resposta.len()
                );
            }
        });
        Self { url, pedidos }
    }

    fn pedidos(&self) -> Vec<Pedido> {
        self.pedidos.lock().unwrap().clone()
    }

    fn unico(&self) -> Pedido {
        let pedidos = self.pedidos();
        assert_eq!(pedidos.len(), 1, "esperado exatamente um envio");
        pedidos[0].clone()
    }
}

fn provedor(nome: &str) -> &'static dyn MunicipalProvider {
    resolve_por_nome(nome).unwrap_or_else(|| panic!("provedor {nome} não registrado"))
}

fn exige_credenciais(nome: &str) -> bool {
    matches!(nome, "Fiorilli" | "EloTech")
}

fn ctx(nome: &str, url: Option<&str>) -> ProviderCtx {
    common::inicializar_bloqueio_rede();
    let pfx = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/certs/novo_cert_cnpj_06157250000116_senha_minhasenha.pfx"
    ))
    .expect("pfx de teste");
    let mut ctx = ProviderCtx::novo(Ambiente::Homologacao, pfx, "minhasenha");
    ctx.cnpj = Some("06157250000116".into());
    ctx.inscricao_municipal = Some("12345".into());
    ctx.codigo_municipio = Some(FORA_DO_CATALOGO.into());
    ctx.endpoint_override = url.map(str::to_owned);
    if exige_credenciais(nome) {
        ctx.credenciais = Some(CredenciaisProvedor {
            usuario: Some(USUARIO.into()),
            senha: Some(SENHA.into()),
            ..Default::default()
        });
    }
    ctx
}

fn emissao() -> EmitInput {
    EmitInput {
        emitente: Emitente {
            cnpj: "06157250000116".into(),
            im: Some("12345".into()),
            razao_social: "PRESTADOR FICTICIO LTDA".into(),
            c_mun: FORA_DO_CATALOGO.into(),
            uf: "MG".into(),
            endereco: None,
            optante_simples: false,
        },
        rps: Rps {
            numero: 15,
            serie: "1".into(),
            tipo: 1,
            data_emissao: "2026-12-20T10:00:00-03:00".into(),
            tomador: Tomador {
                doc: Some("11222333000181".into()),
                razao_social: Some("TOMADOR FICTICIO".into()),
                email: None,
                endereco: Some(Endereco {
                    logradouro: "RUA DE TESTE".into(),
                    numero: "10".into(),
                    complemento: None,
                    bairro: "CENTRO".into(),
                    c_mun: FORA_DO_CATALOGO.into(),
                    uf: "MG".into(),
                    cep: "38540000".into(),
                }),
                im: None,
            },
            servico: Servico {
                valor_centavos: 25000,
                aliquota_iss: Some("2.00".into()),
                item_lista_servico: "0101".into(),
                cnae: Some("6201500".into()),
                discriminacao: "Servico de teste".into(),
                ..Default::default()
            },
            ..Default::default()
        },
    }
}

fn lote(modo_sincrono: bool) -> LoteInput {
    let e = emissao();
    LoteInput {
        numero_lote: 7,
        emitente: e.emitente,
        rps: vec![e.rps],
        modo_sincrono,
    }
}

fn cancelamento() -> CancelInput {
    CancelInput {
        numero_nfse: "500".into(),
        codigo_verificacao: Some(CHAVE.into()),
        motivo: "Erro na emissao".into(),
        codigo_motivo: Some("1".into()),
    }
}

fn substituicao() -> SubstituirInput {
    SubstituirInput {
        cancelamento: cancelamento(),
        rps_substituto: emissao(),
    }
}

fn periodo(tipo_servico: TipoConsultaPeriodo) -> ConsultaPeriodoInput {
    ConsultaPeriodoInput {
        data_inicial: "2026-12-01".into(),
        data_final: "2026-12-20".into(),
        pagina: 1,
        tipo_servico,
    }
}

const POR_RPS: fn() -> ConsultaRpsInput = || ConsultaRpsInput {
    numero: 15,
    serie: "1".into(),
    tipo: 1,
};
const POR_FAIXA: ConsultaFaixaInput = ConsultaFaixaInput {
    numero_inicial: 1,
    numero_final: Some(9),
    pagina: 1,
};

/// Faz todas as operações do provedor, exceto a emissão unitária e a situação do lote, e devolve
/// os pedidos recebidos, na ordem: lote assíncrono, lote síncrono, cancelamento, substituição,
/// lote, RPS, faixa, prestados e tomados.
async fn todas_as_operacoes(nome: &str) -> Vec<Pedido> {
    let p = provedor(nome);
    let mut pedidos = Vec::new();

    let aceito = if nome == "EloTech" {
        "<R><NumeroLote>7</NumeroLote><DataRecebimento>2026-12-20</DataRecebimento></R>"
    } else {
        "<R><NumeroLote>7</NumeroLote><Protocolo>P-7</Protocolo></R>"
    };
    let srv = Servidor::novo(200, aceito);
    let out = p
        .emitir_lote(&lote(false), &ctx(nome, Some(&srv.url)))
        .await
        .unwrap();
    assert_eq!(out.status, Status::Processando, "{nome}: lote assíncrono");
    assert_eq!(out.numero_lote.as_deref(), Some("7"), "{nome}");
    pedidos.push(srv.unico());

    let srv = Servidor::novo(
        200,
        format!("<R><NumeroLote>7</NumeroLote><ListaNfse>{NOTA}</ListaNfse></R>"),
    );
    let out = p
        .emitir_lote(&lote(true), &ctx(nome, Some(&srv.url)))
        .await
        .unwrap();
    assert_eq!(out.status, Status::Autorizado, "{nome}: lote síncrono");
    assert_eq!(out.notas[0].numero_nfse.as_deref(), Some("501"));
    pedidos.push(srv.unico());

    let confirmacao = if nome == "EloTech" {
        "ConfirmacaoCancelamento"
    } else {
        "Confirmacao"
    };
    let srv = Servidor::novo(
        200,
        format!(
            "<R><NfseCancelamento><{confirmacao}><DataHora>2026-12-20T11:00:00</DataHora></{confirmacao}></NfseCancelamento></R>"
        ),
    );
    let out = p
        .cancelar(&cancelamento(), &ctx(nome, Some(&srv.url)))
        .await
        .unwrap();
    assert_eq!(out.status, Status::Cancelado, "{nome}: cancelamento");
    pedidos.push(srv.unico());

    let antiga = NOTA.replace("501", "500");
    let srv = Servidor::novo(
        200,
        format!(
            "<R><RetSubstituicao><NfseSubstituida>{antiga}</NfseSubstituida><NfseSubstituidora>{NOTA}</NfseSubstituidora></RetSubstituicao></R>"
        ),
    );
    let out = p
        .substituir(&substituicao(), &ctx(nome, Some(&srv.url)))
        .await
        .unwrap();
    assert_eq!(
        out.numero_nfse.as_deref(),
        Some("501"),
        "{nome}: substituição"
    );
    pedidos.push(srv.unico());

    let lista = format!(
        "<R><Situacao>4</Situacao><ListaNfse>{NOTA}<ProximaPagina>2</ProximaPagina></ListaNfse></R>"
    );
    let srv = Servidor::novo(200, lista);
    let c = ctx(nome, Some(&srv.url));
    let out = p.consultar_lote("7", &c).await.unwrap();
    assert_eq!(out.situacao, SituacaoLote::ProcessadoComSucesso, "{nome}");
    assert_eq!(out.notas.len(), 1);
    let out = p.consultar_por_rps(&POR_RPS(), &c).await.unwrap();
    assert_eq!(out.codigo_verificacao.as_deref(), Some("COD-501"), "{nome}");
    let out = p.consultar_por_faixa(&POR_FAIXA, &c).await.unwrap();
    assert_eq!(out.proxima_pagina, Some(2), "{nome}");
    for tipo in [TipoConsultaPeriodo::Prestado, TipoConsultaPeriodo::Tomado] {
        let out = p.consultar_por_periodo(&periodo(tipo), &c).await.unwrap();
        assert_eq!(out.notas.len(), 1, "{nome}: {tipo:?}");
    }
    let consultas = srv.pedidos();
    assert_eq!(consultas.len(), 5, "{nome}");
    pedidos.extend(consultas);
    pedidos
}

/// Confere, na ordem de [`todas_as_operacoes`], um trecho de cada corpo e o `SOAPAction`.
fn conferir(nome: &str, pedidos: &[Pedido], esperado: &[(&str, &str)]) {
    assert_eq!(pedidos.len(), esperado.len());
    for (pedido, (trecho, acao)) in pedidos.iter().zip(esperado) {
        assert!(
            pedido.corpo.contains(trecho),
            "{nome}: falta {trecho} em {}",
            pedido.corpo
        );
        assert_eq!(
            pedido.cabecalho("soapaction"),
            Some(*acao),
            "{nome}: {trecho}"
        );
        assert_eq!(pedido.cabecalho("authorization"), None, "{nome}: {trecho}");
    }
}

#[tokio::test]
async fn fiorilli_leva_usuario_e_senha_no_corpo_e_operacoes_com_inicial_minuscula() {
    let p = provedor("Fiorilli");
    assert_eq!(p.versao(), "2.01");
    assert!(p.capabilities().autenticacao.usuario_senha);

    let srv = Servidor::novo(
        200,
        format!("<GerarNfseResposta><ListaNfse>{NOTA}</ListaNfse></GerarNfseResposta>"),
    );
    let mut c = ctx("Fiorilli", Some(&srv.url));
    c.credenciais.as_mut().unwrap().senha = Some("a<b&c".into());
    let out = p.emitir(&emissao(), &c).await.unwrap();
    assert_eq!(out.status, Status::Autorizado);
    assert_eq!(out.numero_nfse.as_deref(), Some("501"));
    assert_eq!(out.link, None);

    let pedido = srv.unico();
    let corpo = &pedido.corpo;
    assert!(corpo.contains("xmlns:nfse=\"http://ws.issweb.fiorilli.com.br/\""));
    assert!(
        corpo.contains(
            "<nfse:gerarNfse><GerarNfseEnvio xmlns=\"http://www.abrasf.org.br/nfse.xsd\">"
        )
    );
    assert!(corpo.contains(&format!(
        "</GerarNfseEnvio><username>{USUARIO}</username><password>a&lt;b&amp;c</password></nfse:gerarNfse>"
    )));
    assert!(corpo.contains("<Aliquota>2.00</Aliquota>"));
    assert!(corpo.contains("<Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\""));
    assert_eq!(pedido.cabecalho("soapaction"), Some("gerarNfse"));
    assert_eq!(pedido.cabecalho("authorization"), None);

    conferir(
        "Fiorilli",
        &todas_as_operacoes("Fiorilli").await,
        &[
            (
                "<nfse:recepcionarLoteRps><EnviarLoteRpsEnvio",
                "recepcionarLoteRps",
            ),
            (
                "<nfse:recepcionarLoteRpsSincrono><EnviarLoteRpsSincronoEnvio",
                "recepcionarLoteRpsSincrono",
            ),
            ("<nfse:cancelarNfse><CancelarNfseEnvio", "cancelarNfse"),
            (
                "<nfse:substituirNfse><SubstituirNfseEnvio",
                "substituirNfse",
            ),
            (
                "<nfse:consultarLoteRps><ConsultarLoteRpsEnvio",
                "consultarLoteRps",
            ),
            (
                "<nfse:consultarNfsePorRps><ConsultarNfseRpsEnvio",
                "consultarNfsePorRps",
            ),
            (
                "<nfse:consultarNfsePorFaixa><ConsultarNfseFaixaEnvio",
                "consultarNfsePorFaixa",
            ),
            (
                "<nfse:consultarNfseServicoPrestado>",
                "consultarNfseServicoPrestado",
            ),
            (
                "<nfse:consultarNfseServicoTomado>",
                "consultarNfseServicoTomado",
            ),
        ],
    );
}

#[tokio::test]
async fn fiorilli_limita_o_lote_a_50_rps() {
    let srv = Servidor::novo(200, "");
    let mut grande = lote(true);
    grande.rps = vec![emissao().rps; 51];
    let erro = provedor("Fiorilli")
        .emitir_lote(&grande, &ctx("Fiorilli", Some(&srv.url)))
        .await
        .unwrap_err();
    assert!(matches!(erro, MunError::Validacao(_)), "{erro}");
    assert!(srv.pedidos().is_empty());
}

#[tokio::test]
async fn betha_usa_operacao_sem_sufixo_e_namespace_proprio() {
    let p = provedor("Betha");
    assert_eq!(p.versao(), "2.02");
    let srv = Servidor::novo(
        200,
        format!("<GerarNfseResposta><ListaNfse>{NOTA}</ListaNfse></GerarNfseResposta>"),
    );
    let out = p
        .emitir(&emissao(), &ctx("Betha", Some(&srv.url)))
        .await
        .unwrap();
    assert_eq!(out.numero_nfse.as_deref(), Some("501"));
    let corpo = srv.unico().corpo;
    assert!(corpo.contains("xmlns:nfse=\"http://www.betha.com.br/e-nota-contribuinte-ws\""));
    assert!(corpo.contains("<nfse:GerarNfse><nfseCabecMsg>"));
    assert!(corpo.contains("versao=&quot;2.02&quot;"));
    assert!(corpo.contains(
        "&lt;GerarNfseEnvio xmlns=&quot;http://www.betha.com.br/e-nota-contribuinte-ws&quot;&gt;"
    ));

    conferir(
        "Betha",
        &todas_as_operacoes("Betha").await,
        &[
            ("<nfse:RecepcionarLoteRps><nfseCabecMsg>", ""),
            ("<nfse:RecepcionarLoteRpsSincrono><nfseCabecMsg>", ""),
            ("<nfse:CancelarNfse><nfseCabecMsg>", ""),
            ("<nfse:SubstituirNfse><nfseCabecMsg>", ""),
            ("<nfse:ConsultarLoteRps><nfseCabecMsg>", ""),
            ("<nfse:ConsultarNfsePorRps><nfseCabecMsg>", ""),
            ("<nfse:ConsultarNfseFaixa><nfseCabecMsg>", ""),
            ("<nfse:ConsultarNfseServicoPrestado><nfseCabecMsg>", ""),
            ("<nfse:ConsultarNfseServicoTomado><nfseCabecMsg>", ""),
        ],
    );
}

#[tokio::test]
async fn betha_nao_manda_teste_para_o_endereco_de_producao() {
    let escopo = common::escopo_rede_bloqueada().await;
    let mut c = ctx("Betha", None);
    c.codigo_municipio = Some("4209300".into());
    let mut nota = emissao();
    nota.emitente.c_mun = "4209300".into();
    let erro = resolve("4209300")
        .unwrap()
        .emitir(&nota, &c)
        .await
        .unwrap_err();
    escopo.assert_nenhuma_tentativa_externa();
    assert!(matches!(erro, MunError::Validacao(_)));
    assert!(erro.to_string().contains("endpoint_override"), "{erro}");
}

#[tokio::test]
async fn fiorilli_e_betha_recusam_campos_que_o_esquema_nao_tem() {
    for nome in ["Fiorilli", "Betha"] {
        let srv = Servidor::novo(200, "");
        let c = ctx(nome, Some(&srv.url));
        let mut com_nbs = emissao();
        com_nbs.rps.servico.nbs = Some("101010100".into());
        let mut com_intermediario = emissao();
        com_intermediario.rps.intermediario = Some(Intermediario {
            doc: "11222333000181".into(),
            ..Default::default()
        });
        for nota in [com_nbs, com_intermediario] {
            let erro = provedor(nome).emitir(&nota, &c).await.unwrap_err();
            assert!(matches!(erro, MunError::Validacao(_)), "{nome}: {erro}");
        }
        assert!(srv.pedidos().is_empty(), "{nome}");
    }
}

#[tokio::test]
async fn pronim_leva_a_versao_no_cabecalho_soap_e_xml_escapado_em_xml_envio() {
    for (nome, versao) in [("Pronim", "2.03"), ("Pronim 2.02", "2.02")] {
        let p = provedor(nome);
        assert_eq!(p.versao(), versao);
        let resultado =
            format!("<GerarNfseResposta><ListaNfse>{NOTA}</ListaNfse></GerarNfseResposta>")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
        let srv = Servidor::novo(
            200,
            format!(
                "<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\"><s:Body><GerarNfseResponse xmlns=\"http://tempuri.org/\"><GerarNfseResult>{resultado}</GerarNfseResult></GerarNfseResponse></s:Body></s:Envelope>"
            ),
        );
        let out = p
            .emitir(&emissao(), &ctx(nome, Some(&srv.url)))
            .await
            .unwrap();
        assert_eq!(out.numero_nfse.as_deref(), Some("501"), "{nome}");
        let pedido = srv.unico();
        assert!(pedido.corpo.contains("xmlns:nfse=\"http://tempuri.org/\""));
        assert!(pedido.corpo.contains(&format!(
            "<soapenv:Header><nfse:cabecalho versao=\"{versao}\"><nfse:versaoDados>{versao}</nfse:versaoDados></nfse:cabecalho></soapenv:Header>"
        )));
        assert!(
            pedido
                .corpo
                .contains("<nfse:GerarNfse><nfse:xmlEnvio>&lt;GerarNfseEnvio xmlns=&quot;")
        );
        assert_eq!(
            pedido.cabecalho("soapaction"),
            Some("http://tempuri.org/INFSEGeracao/GerarNfse")
        );

        conferir(
            nome,
            &todas_as_operacoes(nome).await,
            &[
                (
                    "<nfse:RecepcionarLoteRps><nfse:xmlEnvio>",
                    "http://tempuri.org/INFSEGeracao/RecepcionarLoteRps",
                ),
                (
                    "<nfse:EnviarLoteRpsSincrono><nfse:xmlEnvio>",
                    "http://tempuri.org/INFSEGeracao/EnviarLoteRpsSincrono",
                ),
                (
                    "<nfse:CancelarNfse><nfse:xmlEnvio>",
                    "http://tempuri.org/INFSEGeracao/CancelarNfse",
                ),
                (
                    "<nfse:SubstituirNfse><nfse:xmlEnvio>",
                    "http://tempuri.org/INFSEGeracao/SubstituirNfse",
                ),
                (
                    "<nfse:ConsultarLoteRps><nfse:xmlEnvio>",
                    "http://tempuri.org/INFSEConsultas/ConsultarLoteRps",
                ),
                (
                    "<nfse:ConsultarNfsePorRps><nfse:xmlEnvio>",
                    "http://tempuri.org/INFSEConsultas/ConsultarNfsePorRps",
                ),
                (
                    "<nfse:ConsultarNfsePorFaixa><nfse:xmlEnvio>",
                    "http://tempuri.org/INFSEConsultas/ConsultarNfsePorFaixa",
                ),
                (
                    "<nfse:ConsultarNfseServicoPrestado><nfse:xmlEnvio>",
                    "http://tempuri.org/INFSEConsultas/ConsultarNfseServicoPrestado",
                ),
                (
                    "<nfse:ConsultarNfseServicoTomado><nfse:xmlEnvio>",
                    "http://tempuri.org/INFSEConsultas/ConsultarNfseServicoTomado",
                ),
            ],
        );

        let srv = Servidor::novo(
            200,
            "<R><NumeroLote>7</NumeroLote><Situacao>2</Situacao></R>",
        );
        let out = p
            .consultar_situacao_lote("P-7", &ctx(nome, Some(&srv.url)))
            .await
            .unwrap();
        assert_eq!(out.situacao, SituacaoLote::NaoProcessado);
        assert_eq!(
            srv.unico().cabecalho("soapaction"),
            Some("http://tempuri.org/INFSEConsultas/ConsultarSituacaoLoteRps")
        );
    }
}

#[tokio::test]
async fn elotech_envia_o_esquema_proprio_direto_no_corpo_soap() {
    let requerente = format!(
        "<IdentificacaoRequerente><CpfCnpj><Cnpj>06157250000116</Cnpj></CpfCnpj><InscricaoMunicipal>12345</InscricaoMunicipal><Senha>{SENHA}</Senha><Homologa>true</Homologa></IdentificacaoRequerente>"
    );
    let ns = "xmlns=\"http://shad.elotech.com.br/schemas/iss/nfse_v2_03.xsd\"";
    let raiz = |nome: &str| format!("<soapenv:Body><{nome} {ns}>");
    let raizes = [
        "EnviarLoteRpsEnvio",
        "EnviarLoteRpsSincronoEnvio",
        "CancelarNfseEnvio",
        "SubstituirNfseEnvio",
        "ConsultarLoteRpsEnvio",
        "ConsultarNfseRpsEnvio",
        "ConsultarNfseFaixaEnvio",
        "ConsultarNfseServicoPrestadoEnvio",
        "ConsultarNfseServicoTomadoEnvio",
    ]
    .map(raiz);
    let esperado: Vec<(&str, &str)> = raizes.iter().map(|r| (r.as_str(), "")).collect();
    let pedidos = todas_as_operacoes("EloTech").await;
    conferir("EloTech", &pedidos, &esperado);
    for pedido in &pedidos {
        assert!(pedido.corpo.contains(&requerente), "{}", pedido.corpo);
        assert!(!pedido.corpo.contains("Signature"));
        assert!(!pedido.corpo.contains(" Id="));
        assert!(
            !pedido.corpo.contains(USUARIO),
            "o usuário não faz parte do esquema"
        );
    }

    let envio = &pedidos[0].corpo;
    assert!(envio.contains("<LoteRps versao=\"2.03\"><NumeroLote>7</NumeroLote>"));
    assert!(envio.contains(
        "<ListaItensServico><ItemServico><ItemListaServico>0101</ItemListaServico><CodigoCnae>6201500</CodigoCnae><Descricao>Servico de teste</Descricao><Tributavel>1</Tributavel><Quantidade>1</Quantidade><ValorUnitario>250.00</ValorUnitario><ValorLiquido>250.00</ValorLiquido></ItemServico></ListaItensServico>"
    ));
    assert!(envio.contains(&format!(
        "<MunicipioIncidencia>{FORA_DO_CATALOGO}</MunicipioIncidencia>"
    )));
    assert!(envio.contains("<CodigoPais>1058</CodigoPais><Cep>38540000</Cep>"));
    assert!(!envio.contains("OptanteSimplesNacional"));
    assert!(
        pedidos[2]
            .corpo
            .contains(&format!("<ChaveAcesso>{CHAVE}</ChaveAcesso>"))
    );
    assert!(
        pedidos[4]
            .corpo
            .contains("<NumeroLote>7</NumeroLote></ConsultarLoteRpsEnvio>")
    );
}

#[tokio::test]
async fn elotech_informa_producao_e_desconta_do_valor_liquido() {
    let srv = Servidor::novo(200, "<R><NumeroLote>7</NumeroLote></R>");
    let mut c = ctx("EloTech", Some(&srv.url));
    c.ambiente = Ambiente::Producao;
    let mut com_desconto = lote(false);
    com_desconto.rps[0].servico.desconto_incondicionado_centavos = 1050;
    provedor("EloTech")
        .emitir_lote(&com_desconto, &c)
        .await
        .unwrap();
    let corpo = srv.unico().corpo;
    assert!(corpo.contains("<Homologa>false</Homologa>"));
    assert!(corpo.contains(
        "<ValorUnitario>250.00</ValorUnitario><ValorDesconto>10.50</ValorDesconto><ValorLiquido>239.50</ValorLiquido>"
    ));
}

#[tokio::test]
async fn elotech_so_emite_por_lote_e_aponta_o_caminho() {
    let p = provedor("EloTech");
    assert!(!p.capabilities().emitir_unitario);
    let erro = p
        .emitir(&emissao(), &ctx("EloTech", Some("http://127.0.0.1:1")))
        .await
        .unwrap_err();
    assert!(matches!(erro, MunError::NaoImplementado(_)));
    assert!(erro.to_string().contains("emitir_lote"), "{erro}");
}

#[tokio::test]
async fn elotech_recusa_antes_do_envio_o_que_o_esquema_nao_aceita() {
    let srv = Servidor::novo(200, "");
    let c = ctx("EloTech", Some(&srv.url));
    let p = provedor("EloTech");
    type Alteracao = fn(&mut LoteInput);
    let casos: [(&str, Alteracao); 7] = [
        ("tomador.endereco", |l| l.rps[0].tomador.endereco = None),
        ("regime_especial_tributacao", |l| {
            l.emitente.optante_simples = true
        }),
        ("série", |l| l.rps[0].serie = "NF1".into()),
        ("municipio_incidencia", |l| {
            l.rps[0].servico.c_mun_prestacao = Some("3106200".into())
        }),
        ("cnae", |l| l.rps[0].servico.cnae = None),
        ("desconto", |l| {
            l.rps[0].servico.desconto_incondicionado_centavos = 25001
        }),
        ("intermediário", |l| {
            l.rps[0].intermediario = Some(Intermediario::default())
        }),
    ];
    for (trecho, alterar) in casos {
        let mut entrada = lote(true);
        alterar(&mut entrada);
        let erro = p.emitir_lote(&entrada, &c).await.unwrap_err();
        assert!(matches!(erro, MunError::Validacao(_)), "{trecho}: {erro}");
        assert!(erro.to_string().contains(trecho), "{trecho}: {erro}");
    }
    for chave in [None, Some("COD-501".to_owned())] {
        let mut pedido = cancelamento();
        pedido.codigo_verificacao = chave;
        let erro = p.cancelar(&pedido, &c).await.unwrap_err();
        assert!(erro.to_string().contains("ChaveAcesso"), "{erro}");
    }
    let erro = p.consultar_lote("PROT-7", &c).await.unwrap_err();
    assert!(erro.to_string().contains("número do lote"), "{erro}");
    assert!(srv.pedidos().is_empty());
}

#[tokio::test]
async fn tributus_e_sintese_usam_o_envelope_padrao_da_abrasf_204() {
    for nome in ["Tributus", "Sintese"] {
        let p = provedor(nome);
        assert_eq!(p.versao(), "2.04");
        let srv = Servidor::novo(
            200,
            format!("<GerarNfseResposta><ListaNfse>{NOTA}</ListaNfse></GerarNfseResposta>"),
        );
        let out = p
            .emitir(&emissao(), &ctx(nome, Some(&srv.url)))
            .await
            .unwrap();
        assert_eq!(out.status, Status::Autorizado);
        let pedido = srv.unico();
        assert!(
            pedido
                .corpo
                .contains("<nfse:GerarNfseRequest><nfseCabecMsg>")
        );
        assert!(pedido.corpo.contains("versao=&quot;2.04&quot;"));
        assert_eq!(
            pedido.cabecalho("soapaction"),
            Some("http://nfse.abrasf.org.br/GerarNfse")
        );
        assert_eq!(todas_as_operacoes(nome).await.len(), 9);
    }
}

#[tokio::test]
async fn rejeicao_chega_estruturada_em_todos_os_provedores() {
    for nome in TIER2 {
        let p = provedor(nome);
        let srv = Servidor::novo(200, format!("<R>{REJEICAO}</R>"));
        let c = ctx(nome, Some(&srv.url));
        let out = p.emitir_lote(&lote(true), &c).await.unwrap();
        assert_eq!(out.status, Status::Rejeitado, "{nome}");
        assert_eq!(out.mensagens[0].codigo, "E160", "{nome}");
        assert_eq!(out.mensagens[0].correcao.as_deref(), Some("Revise o XML"));
        let lote_assincrono = p.emitir_lote(&lote(false), &c).await.unwrap();
        assert_eq!(lote_assincrono.status, Status::Rejeitado, "{nome}");
        for out in [
            p.cancelar(&cancelamento(), &c).await.unwrap(),
            p.substituir(&substituicao(), &c).await.unwrap(),
            p.consultar_por_rps(&POR_RPS(), &c).await.unwrap(),
        ] {
            assert_eq!(out.status, Status::Rejeitado, "{nome}");
            assert!(
                out.motivo
                    .unwrap()
                    .starts_with("E160: Arquivo em desacordo")
            );
        }
        let lista = p.consultar_por_faixa(&POR_FAIXA, &c).await.unwrap();
        assert!(lista.notas.is_empty());
        assert_eq!(lista.mensagens[0].codigo, "E160");
    }
}

#[tokio::test]
async fn capabilities_e_operacoes_dizem_a_mesma_coisa() {
    for nome in TIER2 {
        let p = provedor(nome);
        let caps = p.capabilities();
        assert!(
            caps.emitir_lote_sincrono && caps.emitir_lote_assincrono,
            "{nome}"
        );
        assert!(
            caps.cancelar && caps.substituir && caps.consultar_lote,
            "{nome}"
        );
        assert!(caps.consultar_por_rps && caps.consultar_por_faixa && caps.consultar_por_periodo);
        assert!(!caps.gerar_link && !caps.consultar_link && !caps.consultar_por_numero);
        assert!(!caps.autenticacao.token, "{nome}");
        assert_eq!(
            caps.autenticacao.usuario_senha,
            exige_credenciais(nome),
            "{nome}"
        );
        assert_eq!(caps.emitir_unitario, nome != "EloTech");
        assert_eq!(caps.consultar_situacao_lote, nome.starts_with("Pronim"));

        let c = ctx(nome, Some("http://127.0.0.1:1"));
        if !caps.consultar_situacao_lote {
            let erro = p.consultar_situacao_lote("7", &c).await.unwrap_err();
            assert!(
                matches!(erro, MunError::NaoImplementado(_)),
                "{nome}: {erro}"
            );
        }
        let erro = p.consultar("1", &c).await.unwrap_err();
        assert!(
            matches!(erro, MunError::NaoImplementado(_)),
            "{nome}: {erro}"
        );
        let link = LinkParams {
            numero_nfse: "1".into(),
            codigo_verificacao: None,
            cnpj_prestador: "06157250000116".into(),
            inscricao_municipal: None,
            codigo_municipio: FORA_DO_CATALOGO.into(),
        };
        assert_eq!(p.gerar_link(&link), None);
    }
}

#[tokio::test]
async fn sem_endpoint_conhecido_a_chamada_falha_em_vez_de_usar_outra_cidade() {
    let escopo = common::escopo_rede_bloqueada().await;
    for nome in TIER2 {
        // A Betha tem um endereço único em produção; os outros, não.
        if nome == "Betha" {
            continue;
        }
        let mut c = ctx(nome, None);
        c.ambiente = Ambiente::Producao;
        let p = provedor(nome);
        for erro in [
            p.emitir_lote(&lote(true), &c).await.unwrap_err(),
            p.cancelar(&cancelamento(), &c).await.unwrap_err(),
            p.consultar_por_rps(&POR_RPS(), &c).await.unwrap_err(),
        ] {
            escopo.assert_nenhuma_tentativa_externa();
            assert!(matches!(erro, MunError::Validacao(_)), "{nome}: {erro}");
            assert!(
                erro.to_string().contains("endpoint_override"),
                "{nome}: {erro}"
            );
        }
    }
    escopo.assert_nenhuma_tentativa_externa();
}

#[tokio::test]
async fn provedor_nao_atende_municipio_que_e_de_outro() {
    let escopo = common::escopo_rede_bloqueada().await;
    // Rio de Janeiro (Padrão Nacional), Brasília (ISSNet) e Santana de Parnaíba (Simpliss).
    for ibge in ["3304557", "5300108", "3547304"] {
        for nome in TIER2 {
            let srv = Servidor::novo(200, "");
            let mut nota = lote(true);
            nota.emitente.c_mun = ibge.into();
            let erro = provedor(nome)
                .emitir_lote(&nota, &ctx(nome, Some(&srv.url)))
                .await
                .unwrap_err();
            assert!(erro.to_string().contains(ibge), "{nome}: {erro}");
            assert!(srv.pedidos().is_empty(), "{nome}");
        }
    }
    escopo.assert_nenhuma_tentativa_externa();
}

#[tokio::test]
async fn credenciais_ausentes_sao_erro_antes_do_envio() {
    let escopo = common::escopo_rede_bloqueada().await;
    let srv = Servidor::novo(200, "");
    for nome in ["Fiorilli", "EloTech"] {
        for (usuario, senha) in [
            (None, None),
            (Some(USUARIO), None),
            (Some(USUARIO), Some("")),
        ] {
            let mut c = ctx(nome, Some(&srv.url));
            c.credenciais = Some(CredenciaisProvedor {
                usuario: usuario.map(str::to_owned),
                senha: senha.map(str::to_owned),
                ..Default::default()
            });
            let erro = provedor(nome)
                .emitir_lote(&lote(true), &c)
                .await
                .unwrap_err();
            assert!(
                matches!(erro, MunError::CredenciaisAusentes(_)),
                "{nome}: {erro}"
            );
            assert!(!erro.to_string().contains(USUARIO), "{nome}: {erro}");
        }
        let mut c = ctx(nome, Some(&srv.url));
        c.credenciais = None;
        let erro = provedor(nome).consultar_lote("7", &c).await.unwrap_err();
        assert!(
            matches!(erro, MunError::CredenciaisAusentes(_)),
            "{nome}: {erro}"
        );
    }
    assert!(srv.pedidos().is_empty());
    escopo.assert_nenhuma_tentativa_externa();
}

#[tokio::test]
async fn quem_nao_confirma_credenciais_recusa_em_vez_de_envia_las() {
    let escopo = common::escopo_rede_bloqueada().await;
    for nome in ["Betha", "Pronim", "Pronim 2.02", "Tributus", "Sintese"] {
        let srv = Servidor::novo(200, "");
        let mut c = ctx(nome, Some(&srv.url));
        c.credenciais = ctx("Fiorilli", None).credenciais;
        let erro = provedor(nome).emitir(&emissao(), &c).await.unwrap_err();
        let texto = format!("{erro} {erro:?}");
        assert!(matches!(erro, MunError::Validacao(_)), "{nome}: {erro}");
        assert!(!texto.contains(USUARIO) && !texto.contains(SENHA), "{nome}");
        assert!(srv.pedidos().is_empty(), "{nome}");
    }
    escopo.assert_nenhuma_tentativa_externa();
}

#[tokio::test]
async fn usuario_e_senha_nao_aparecem_em_debug_nem_em_erro() {
    let sem_segredo = |onde: &str, texto: String| {
        assert!(!texto.contains(USUARIO), "{onde}: {texto}");
        assert!(!texto.contains(SENHA), "{onde}: {texto}");
    };
    for nome in ["Fiorilli", "EloTech"] {
        // Porta reservada e sem servidor: a conexão falha na própria máquina.
        let c = ctx(nome, Some("http://127.0.0.1:1"));
        sem_segredo("ProviderCtx", format!("{c:?} {c:#?}"));
        sem_segredo("credenciais", format!("{:?}", c.credenciais));
        let erro = provedor(nome)
            .emitir_lote(&lote(true), &c)
            .await
            .unwrap_err();
        assert!(matches!(erro, MunError::Transporte(_)), "{nome}: {erro}");
        sem_segredo(nome, format!("{erro} {erro:?}"));

        let srv = Servidor::novo(500, format!("<R>{REJEICAO}</R>"));
        let out = provedor(nome)
            .emitir_lote(&lote(true), &ctx(nome, Some(&srv.url)))
            .await
            .unwrap();
        assert_eq!(out.status, Status::Rejeitado);
        sem_segredo(nome, format!("{out:?}"));
    }

    let c = ctx("EloTech", None);
    sem_segredo(
        "Requerente",
        format!("{:?}", Requerente::do_contexto(&c).unwrap()),
    );
    let mut curta = c.clone();
    curta.credenciais.as_mut().unwrap().senha = Some("xyz98".into());
    let erro = Requerente::do_contexto(&curta).unwrap_err();
    assert!(!format!("{erro} {erro:?}").contains("xyz98"));
}

#[test]
fn catalogo_nao_repete_ibge_e_concorda_com_o_registro() {
    let lista = listar_municipios_mapeados();
    let unicos: HashSet<&str> = lista.iter().map(|m| m.ibge.as_str()).collect();
    assert_eq!(unicos.len(), lista.len(), "IBGE repetido no catálogo");

    for m in &lista {
        match &m.destino {
            DestinoNfse::PadraoNacional => assert!(!is_municipal(&m.ibge), "{}", m.nome),
            DestinoNfse::Municipal(b) => {
                assert_eq!(resolve(&m.ibge).unwrap().nome(), b.provedor, "{}", m.nome);
            }
            DestinoNfse::NacionalMunicipal(b) => {
                assert_eq!(resolve(&m.ibge).unwrap().nome(), b.provedor, "{}", m.nome);
            }
        }
    }

    // Nenhum código é atendido por dois provedores.
    let mut atendidos = HashSet::new();
    let tier1 = ["SAOPAULO", "ISSNet", "Giss", "DSF", "WebISS", "Simpliss"];
    for nome in tier1.into_iter().chain(TIER2) {
        for ibge in provedor(nome).municipios() {
            assert!(atendidos.insert(*ibge), "{ibge} tem dois provedores");
            assert!(unicos.contains(ibge), "{ibge} ({nome}) fora do catálogo");
        }
    }
}

#[test]
fn tier2_nao_ocupa_codigos_reservados_a_outros_provedores() {
    let reservados = [
        "1100205", "2927408", "3548708", "4125506", "4202404", "4204202", "4104808", "4202008",
    ];
    for nome in TIER2 {
        for ibge in provedor(nome).municipios() {
            assert!(!reservados.contains(ibge), "{nome}: {ibge}");
        }
    }
}

#[test]
fn lages_resolve_para_a_betha() {
    let p = resolve("4209300").unwrap();
    assert_eq!(p.nome(), "Betha");
    let Some(DestinoNfse::Municipal(b)) = resolve_municipio("4209300") else {
        panic!("Lages deve ser municipal");
    };
    assert_eq!(b.versao, p.versao());
    assert_eq!(
        b.endpoint_producao,
        "https://nota-eletronica.betha.cloud/rps/ws"
    );
}
