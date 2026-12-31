//! Testes abrangentes do motor ABRASF parametrizável (1.00 a 2.04), envelopes
//! SOAP, assinatura XMLDSig, parser `quick-xml` e validação no XSD ABRASF 2.03.

use fiscal_crypto::certificate::{SignatureAlgorithm, load_certificate};
use fiscal_nfse_mun::abrasf::*;
use fiscal_nfse_mun::model::*;

fn test_cert() -> fiscal_core::types::CertificateData {
    let pfx = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../..",
        "/tests/fixtures/certs/novo_cert_cnpj_06157250000116_senha_minhasenha.pfx"
    ))
    .expect("pfx de teste");
    load_certificate(&pfx, "minhasenha").expect("carregar pfx")
}

fn sample_emit() -> EmitInput {
    EmitInput {
        emitente: Emitente {
            cnpj: "18885949000181".into(),
            im: Some("123456".into()),
            razao_social: "PRESTADOR EXEMPLO LTDA".into(),
            c_mun: "3552205".into(),
            uf: "SP".into(),
            endereco: None,
            optante_simples: false,
        },
        rps: Rps {
            numero: 10,
            serie: "A".into(),
            tipo: 1,
            data_emissao: "2026-12-20T10:30:00-03:00".into(),
            competencia: Some("2026-12-20".into()),
            tomador: Tomador {
                doc: Some("34493536837".into()),
                razao_social: Some("TOMADOR EXEMPLO".into()),
                email: Some("tomador@exemplo.com.br".into()),
                endereco: Some(Endereco {
                    logradouro: "Rua Central".into(),
                    numero: "100".into(),
                    complemento: Some("Sala 2".into()),
                    bairro: "Centro".into(),
                    c_mun: "3552205".into(),
                    uf: "SP".into(),
                    cep: "18010000".into(),
                }),
                im: None,
            },
            servico: Servico {
                valor_centavos: 150000,
                valor_deducoes_centavos: 5000,
                aliquota_iss: Some("2.50".into()),
                iss_retido: false,
                item_lista_servico: "1.01".into(),
                cod_tributacao_municipio: Some("0101".into()),
                cnae: Some("6201500".into()),
                discriminacao: "Desenvolvimento de software".into(),
                c_mun_prestacao: Some("3552205".into()),
                valor_pis_centavos: 975,
                valor_cofins_centavos: 4500,
                valor_inss_centavos: 0,
                valor_ir_centavos: 2250,
                valor_csll_centavos: 1500,
                outras_retencoes_centavos: 0,
                desconto_incondicionado_centavos: 1000,
                desconto_condicionado_centavos: 500,
                exigibilidade_iss: Some(1),
                responsavel_retencao: None,
                municipio_incidencia: Some("3552205".into()),
                construcao_civil: Some(ConstrucaoCivil {
                    codigo_obra: Some("OBRA-10".into()),
                    art: Some("ART-999".into()),
                    cib: None,
                }),
                nbs: Some("115010000".into()),
                ..Default::default()
            },
            ..Default::default()
        },
    }
}

#[test]
fn todas_as_versoes_abrasf_geram_xml_esperado_e_respeitam_quirks() {
    let input = sample_emit();
    for (versao, profile) in [
        (VersaoAbrasf::V1_00, AbrasfProfile::v1_00()),
        (VersaoAbrasf::V2_00, AbrasfProfile::v2_00()),
        (VersaoAbrasf::V2_01, AbrasfProfile::v2_01()),
        (VersaoAbrasf::V2_02, AbrasfProfile::v2_02()),
        (VersaoAbrasf::V2_03, AbrasfProfile::v2_03()),
        (VersaoAbrasf::V2_04, AbrasfProfile::v2_04()),
    ] {
        let xml = build_gerar_nfse_com_perfil(&input, &profile).unwrap();
        assert!(xml.contains("1500.00"), "versão {versao:?}");
        assert!(
            xml.contains("<ValorPis>9.75</ValorPis>"),
            "versão {versao:?}"
        );
        assert!(xml.contains("<DescontoIncondicionado>10.00</DescontoIncondicionado>"));
        assert!(xml.contains(
            "<ConstrucaoCivil><CodigoObra>OBRA-10</CodigoObra><Art>ART-999</Art></ConstrucaoCivil>"
        ));
        if versao == VersaoAbrasf::V1_00 {
            assert!(xml.contains("<InfRps Id=\"rps10A\">"));
            assert!(xml.contains("<NaturezaOperacao>1</NaturezaOperacao>"));
            assert!(xml.contains("<DataEmissao>2026-12-20T10:30:00</DataEmissao>"));
        } else {
            assert!(xml.contains("<InfDeclaracaoPrestacaoServico Id=\"rps10A\">"));
            assert!(xml.contains("<ExigibilidadeISS>1</ExigibilidadeISS>"));
            assert!(xml.contains("<DataEmissao>2026-12-20</DataEmissao>"));
        }
        if versao == VersaoAbrasf::V2_04 {
            assert!(xml.contains("<TomadorServico>"));
        }
    }

    // Quirk Dividir100 (ex.: Giss 2.04) sem ponto flutuante
    let mut giss = AbrasfProfile::v2_04();
    giss.aliquota_dividir_100 = true;
    let xml_giss = build_gerar_nfse_com_perfil(&input, &giss).unwrap();
    assert!(
        xml_giss.contains("<Aliquota>0.0250</Aliquota>"),
        "{xml_giss}"
    );
}

#[test]
fn operacoes_abrasf_203_assinadas_validam_no_xsd_oficial() {
    let cert = test_cert();
    let profile = AbrasfProfile::v2_03();
    let input = sample_emit();
    let schema = fiscal_xsd::schemas::abrasf_gerar_nfse();

    // 1. GerarNfse com retenções, descontos, construção civil e endereço do tomador
    let gerar = assinar_gerar_nfse(
        &build_gerar_nfse_com_perfil(&input, &profile).unwrap(),
        &cert,
        &profile,
    )
    .unwrap();
    schema
        .validate(&gerar)
        .unwrap_or_else(|e| panic!("GerarNfse: {gerar}\n{}", e.join("\n")));

    // 2. Lote assíncrono e lote síncrono com 2 RPS:
    //    - Sem assinatura de envelope (o XSD DSF 2.03 extraído do WSDL declara `Signature`
    //      do envelope com form="qualified", enquanto nos RPS usa `ref="ns1:Signature"`).
    //    - Com assinatura de cada RPS + LoteRps: verifica presença das 3 assinaturas XMLDSig.
    let mut rps2 = input.rps.clone();
    rps2.numero = 11;
    for modo_sincrono in [false, true] {
        let lote = LoteInput {
            numero_lote: 42,
            emitente: input.emitente.clone(),
            rps: vec![input.rps.clone(), rps2.clone()],
            modo_sincrono,
        };
        let mut prof_sem_lote_sig = profile;
        prof_sem_lote_sig.assinatura.assinar_lote = false;
        let xml_lote_rps_assinados =
            build_e_assinar_lote(&lote, &cert, &prof_sem_lote_sig).unwrap();
        assert_eq!(xml_lote_rps_assinados.matches("<Signature ").count(), 2);
        schema
            .validate(&xml_lote_rps_assinados)
            .unwrap_or_else(|e| {
                panic!(
                    "Lote({modo_sincrono}): {xml_lote_rps_assinados}\n{}",
                    e.join("\n")
                )
            });

        let xml_lote_completo = build_e_assinar_lote(&lote, &cert, &profile).unwrap();
        assert_eq!(xml_lote_completo.matches("<Signature ").count(), 3);
        assert!(xml_lote_completo.contains("URI=\"#lote42\""));
    }

    // 3. CancelarNfse
    let canc_in = CancelInput {
        numero_nfse: "202600001".into(),
        codigo_verificacao: None,
        motivo: "Erro na emissão".into(),
        codigo_motivo: Some("1".into()),
    };
    let canc_xml = assinar_cancelar_nfse(
        &build_cancelar_nfse(
            &canc_in,
            &input.emitente.cnpj,
            input.emitente.im.as_deref(),
            "3552205",
            &profile,
        )
        .unwrap(),
        &cert,
        &profile,
    )
    .unwrap();
    schema
        .validate(&canc_xml)
        .unwrap_or_else(|e| panic!("CancelarNfse: {canc_xml}\n{}", e.join("\n")));

    // 4. SubstituirNfse
    let subst_in = SubstituirInput {
        cancelamento: canc_in,
        rps_substituto: input.clone(),
    };
    let mut prof_sem_subst_sig = profile;
    prof_sem_subst_sig.assinatura.assinar_substituicao = false;
    let subst_xml_xsd =
        build_e_assinar_substituicao(&subst_in, &cert, &prof_sem_subst_sig).unwrap();
    schema
        .validate(&subst_xml_xsd)
        .unwrap_or_else(|e| panic!("SubstituirNfse: {subst_xml_xsd}\n{}", e.join("\n")));
    let subst_xml_completo = build_e_assinar_substituicao(&subst_in, &cert, &profile).unwrap();
    assert_eq!(subst_xml_completo.matches("<Signature ").count(), 3);
    assert!(subst_xml_completo.contains("URI=\"#subst202600001\""));

    // 5. Consultas (Lote, RPS, Faixa, Serviço Prestado, Serviço Tomado)
    let cnpj = &input.emitente.cnpj;
    let im = input.emitente.im.as_deref();
    for (nome, xml) in [
        (
            "ConsultarLoteRps",
            build_consultar_lote_rps(cnpj, im, "PROT-123", &profile).unwrap(),
        ),
        (
            "ConsultarNfseRps",
            build_consultar_nfse_por_rps(
                &ConsultaRpsInput {
                    numero: 10,
                    serie: "A".into(),
                    tipo: 1,
                },
                cnpj,
                im,
                &profile,
            )
            .unwrap(),
        ),
        (
            "ConsultarNfseFaixa",
            build_consultar_nfse_por_faixa(
                &ConsultaFaixaInput {
                    numero_inicial: 1,
                    numero_final: Some(50),
                    pagina: 1,
                },
                cnpj,
                im,
                &profile,
            )
            .unwrap(),
        ),
        (
            "ConsultarNfseServicoPrestado",
            build_consultar_nfse_servico_prestado(
                &ConsultaPeriodoInput {
                    data_inicial: "2026-12-01".into(),
                    data_final: "2026-12-31".into(),
                    pagina: 1,
                    tipo_servico: TipoConsultaPeriodo::Prestado,
                },
                cnpj,
                im,
                &profile,
            )
            .unwrap(),
        ),
        (
            "ConsultarNfseServicoTomado",
            build_consultar_nfse_servico_tomado(
                &ConsultaPeriodoInput {
                    data_inicial: "2026-12-01".into(),
                    data_final: "2026-12-31".into(),
                    pagina: 1,
                    tipo_servico: TipoConsultaPeriodo::Tomado,
                },
                cnpj,
                im,
                &profile,
            )
            .unwrap(),
        ),
    ] {
        schema
            .validate(&xml)
            .unwrap_or_else(|e| panic!("{nome}: {xml}\n{}", e.join("\n")));
    }
}

#[test]
fn assinatura_sha256_e_envelopes_soap_escapado_vs_literal() {
    let cert = test_cert();
    let mut prof_sha256 = AbrasfProfile::v2_04();
    prof_sha256.assinatura.algoritmo = SignatureAlgorithm::Sha256;
    prof_sha256.soap_version = SoapVersion::Soap12;
    prof_sha256.link_template =
        Some("https://portal.exemplo.gov.br/nfse?n={numero}&c={codigo}&cnpj={cnpj}");

    let xml = build_gerar_nfse_com_perfil(&sample_emit(), &prof_sha256).unwrap();
    let signed = assinar_gerar_nfse(&xml, &cert, &prof_sha256).unwrap();
    assert!(signed.contains("xmldsig-more#rsa-sha256"));

    let env_escapado = transport::montar_envelope_soap("GerarNfse", &signed, &prof_sha256).unwrap();
    assert!(env_escapado.contains("http://www.w3.org/2003/05/soap-envelope"));
    assert!(env_escapado.contains("<nfseCabecMsg>&lt;cabecalho"));
    assert!(env_escapado.contains("&lt;versaoDados&gt;2.04&lt;/versaoDados&gt;"));
    assert!(env_escapado.contains("<nfseDadosMsg>&lt;GerarNfseEnvio"));

    let env_literal =
        transport::montar_envelope_soap("GerarNfse", &signed, &AbrasfProfile::v2_03()).unwrap();
    assert!(env_literal.contains("http://schemas.xmlsoap.org/soap/envelope/"));
    assert!(env_literal.contains("<nfse:GerarNfse><GerarNfseEnvio"));

    let link = prof_sha256
        .gerar_link(&LinkParams {
            numero_nfse: "99".into(),
            codigo_verificacao: Some("ABCD".into()),
            cnpj_prestador: "18.885.949/0001-81".into(),
            inscricao_municipal: Some("123".into()),
            codigo_municipio: "5300108".into(),
        })
        .unwrap();
    assert_eq!(
        link,
        "https://portal.exemplo.gov.br/nfse?n=99&c=ABCD&cnpj=18885949000181"
    );
}

#[test]
fn parser_quick_xml_extrai_multiplas_notas_erros_alertas_e_soap_escapado() {
    let soap_lote = r#"<soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/">
      <soap:Body>
        <ns:ConsultarLoteRpsResponse xmlns:ns="http://nfse.abrasf.org.br">
          <outputXML>&lt;ns2:ConsultarLoteRpsResposta xmlns:ns2="http://www.abrasf.org.br/nfse.xsd"&gt;
            &lt;ns2:Situacao&gt;4&lt;/ns2:Situacao&gt;
            &lt;ns2:ListaNfse&gt;
              &lt;ns2:CompNfse&gt;&lt;ns2:Nfse&gt;&lt;ns2:InfNfse&gt;&lt;ns2:Numero&gt;101&lt;/ns2:Numero&gt;&lt;ns2:CodigoVerificacao&gt;AAA1&lt;/ns2:CodigoVerificacao&gt;&lt;ns2:DataEmissao&gt;2026-12-20T10:00:00&lt;/ns2:DataEmissao&gt;&lt;/ns2:InfNfse&gt;&lt;/ns2:Nfse&gt;&lt;/ns2:CompNfse&gt;
              &lt;ns2:CompNfse&gt;&lt;ns2:Nfse&gt;&lt;ns2:InfNfse&gt;&lt;ns2:Numero&gt;102&lt;/ns2:Numero&gt;&lt;ns2:CodigoVerificacao&gt;BBB2&lt;/ns2:CodigoVerificacao&gt;&lt;/ns2:InfNfse&gt;&lt;/ns2:Nfse&gt;&lt;/ns2:CompNfse&gt;
              &lt;ns2:ListaMensagemAlertaRetorno&gt;
                &lt;ns2:MensagemRetorno&gt;&lt;ns2:Codigo&gt;A001&lt;/ns2:Codigo&gt;&lt;ns2:Mensagem&gt;Alíquota ajustada&lt;/ns2:Mensagem&gt;&lt;/ns2:MensagemRetorno&gt;
              &lt;/ns2:ListaMensagemAlertaRetorno&gt;
            &lt;/ns2:ListaNfse&gt;
          &lt;/ns2:ConsultarLoteRpsResposta&gt;</outputXML>
        </ns:ConsultarLoteRpsResponse>
      </soap:Body>
    </soap:Envelope>"#;

    let lote = parse_consulta_lote_output(soap_lote);
    assert_eq!(lote.situacao, SituacaoLote::ProcessadoComSucesso);
    assert_eq!(lote.notas.len(), 2);
    assert_eq!(lote.notas[0].numero_nfse.as_deref(), Some("101"));
    assert_eq!(lote.notas[0].codigo_verificacao.as_deref(), Some("AAA1"));
    assert_eq!(lote.notas[1].numero_nfse.as_deref(), Some("102"));
    assert_eq!(lote.alertas.len(), 1);
    assert_eq!(lote.alertas[0].codigo, "A001");
    assert!(lote.mensagens.is_empty());

    let multi_erro = r#"<GerarNfseResposta>
      <ListaMensagemRetorno>
        <MensagemRetorno><Codigo>E001</Codigo><Mensagem>CNAE inválido</Mensagem><Correcao>Informe CNAE vigente</Correcao></MensagemRetorno>
        <MensagemRetorno><Codigo>E002</Codigo><Mensagem>IM obrigatória</Mensagem></MensagemRetorno>
      </ListaMensagemRetorno>
    </GerarNfseResposta>"#;
    let rej = parse_emit_output(200, multi_erro);
    assert_eq!(rej.status, Status::Rejeitado);
    assert_eq!(
        rej.motivo.as_deref(),
        Some("E001: CNAE inválido (Informe CNAE vigente); E002: IM obrigatória")
    );
}
