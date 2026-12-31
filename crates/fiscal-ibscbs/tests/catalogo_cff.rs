use fiscal_core::FiscalDate;
use fiscal_core::newtypes::Rate4;
use fiscal_ibscbs::Erro;
#[cfg(feature = "serde")]
use fiscal_ibscbs::Tributo;
#[cfg(feature = "serde")]
use fiscal_ibscbs::classificacao::TipoAliquota;
use fiscal_ibscbs::classificacao::{
    Anexo, CatalogoTributario, Documento, Grupo, IndicadorOperacao, PercentualCredPres, Regra,
    TipoCodigoAnexo, classificar, credito_presumido, indicador_operacao,
};

fn dia(s: &str) -> FiscalDate {
    s.parse().unwrap()
}

#[test]
fn catalogo_embarcado_mantem_retrocompatibilidade_e_anexos() {
    let catalogo = CatalogoTributario::embarcado();
    assert_eq!(catalogo.csts().len(), 18);
    assert_eq!(catalogo.classificacoes().len(), 182);
    assert_eq!(catalogo.creditos_presumidos().len(), 13);
    assert!(!catalogo.anexos().is_empty());
    assert!(!catalogo.indicadores_operacao().is_empty());

    // Função legada continua devolvendo referência estática e inclui nro_anexo e url_legislacao.
    let cesta = classificar("200", "200003", dia("2027-03-01")).unwrap();
    assert_eq!(cesta.nro_anexo, Some(1));
    assert!(cesta.url_legislacao.is_some());

    // Catálogo embarcado resolve a mesma classificação.
    let cesta_cat = catalogo
        .classificar("200", "200003", dia("2027-03-01"))
        .unwrap();
    assert_eq!(cesta_cat.codigo, "200003");
    assert_eq!(cesta_cat.nro_anexo, Some(1));
    assert_eq!(cesta_cat.reducao_ibs, Rate4(1_000_000));
    assert_eq!(catalogo.regra(cesta_cat, Grupo::Reducao), Regra::Exige);

    // PercentualCredPres tipado em CCredPres legado e no catálogo.
    let cred03 = credito_presumido("03").unwrap();
    assert_eq!(
        cred03.percentual_cbs_tipado(),
        Some(PercentualCredPres::Fixo(Rate4(70_000)))
    );
    let cred09 = credito_presumido("09").unwrap();
    assert_eq!(
        cred09.percentual_ibs_tipado(),
        Some(PercentualCredPres::Fixo(Rate4(75_000)))
    );
    let cred01 = credito_presumido("01").unwrap();
    assert!(matches!(
        cred01.percentual_cbs_tipado(),
        Some(PercentualCredPres::RegraTextual(_))
    ));
    let cred13 = catalogo.credito_presumido("13").unwrap();
    assert_eq!(
        cred13.percentual_cbs_tipado(),
        Some(PercentualCredPres::Fixo(Rate4(70_000)))
    );
}

#[test]
fn busca_anexos_por_prefixo_ncm_e_nbs_com_excecoes_e_vigencia() {
    let catalogo = CatalogoTributario::embarcado();
    let data = dia("2027-03-01");

    // Prefixo de 4 dígitos (1006 -> casa NCM completo 1006.30.21)
    let arroz = catalogo.anexos_por_ncm("1006.30.21", data);
    assert_eq!(arroz.len(), 1);
    assert_eq!(arroz[0].nro_anexo, 1);
    assert!(!arroz[0].possui_excecao());

    // Prefixo de 4 dígitos com exceção legal associada (0402 -> leite em pó, exceto leite condensado)
    let leite = catalogo.anexos_por_ncm("04021010", data);
    assert_eq!(leite.len(), 1);
    assert!(leite[0].possui_excecao());
    assert!(
        leite[0]
            .desc_excecao
            .as_deref()
            .unwrap()
            .contains("condensado")
    );

    // Prefixo de 2 dígitos (capítulo 08 -> frutas frescas)
    let fruta = catalogo.anexos_por_ncm("08039000", data);
    assert_eq!(fruta.len(), 1);
    assert_eq!(fruta[0].nro_anexo, 15);
    assert!(fruta[0].possui_excecao());

    // Prefixo de 6 dígitos (071333 -> feijões)
    let feijao = catalogo.anexos_por_ncm("07133399", data);
    assert_eq!(feijao.len(), 1);
    assert_eq!(feijao[0].nro_anexo, 1);

    // Código de 8 dígitos exato (04051000 -> manteiga)
    let manteiga = catalogo.anexos_por_ncm("04051000", data);
    assert_eq!(manteiga.len(), 1);
    assert_eq!(manteiga[0].cod_ncm_nbs, "04051000");

    // NBS de 9 dígitos com pontos
    let educacao = catalogo.anexos_por_nbs("1.2201.10.00", data);
    assert_eq!(educacao.len(), 1);
    assert_eq!(educacao[0].nro_anexo, 2);
    assert_eq!(educacao[0].tipo_codigo, TipoCodigoAnexo::Nbs);

    // Fora de vigência não retorna nada
    assert!(
        catalogo
            .anexos_por_ncm("10063021", dia("2025-12-31"))
            .is_empty()
    );

    // Anexo customizado com 2 níveis (2 dígitos e 6 dígitos) ordena do mais específico para o genérico
    let a2 = Anexo::new(
        1,
        "Anexo teste",
        "1",
        "Capítulo 10",
        "10",
        TipoCodigoAnexo::Ncm,
        (2026, 1, 1),
    );
    let a6 = Anexo::new(
        1,
        "Anexo teste",
        "2",
        "Subposição 100630",
        "1006.30",
        TipoCodigoAnexo::Ncm,
        (2026, 1, 1),
    );
    let cat_custom = CatalogoTributario::novo(vec![], vec![], vec![], vec![a2, a6], vec![]);
    let achados = cat_custom.anexos_por_ncm("10063021", data);
    assert_eq!(achados.len(), 2);
    assert_eq!(achados[0].cod_ncm_nbs, "100630");
    assert_eq!(achados[1].cod_ncm_nbs, "10");
}

#[test]
fn consulta_indicador_operacao_embarcado() {
    let f_retirada = indicador_operacao("010104").unwrap();
    assert!(f_retirada.aceita(Documento::Nfe));
    assert!(!f_retirada.aceita(Documento::Nfce));
    assert!(f_retirada.vigente(dia("2027-03-01")));

    let servico = indicador_operacao("100301").unwrap();
    assert!(servico.aceita(Documento::Nfse));
    assert!(!servico.aceita(Documento::Nfe));

    assert_eq!(
        indicador_operacao("999999"),
        Err(Erro::IndicadorOperacaoInexistente("999999".into()))
    );

    let custom = IndicadorOperacao::new(
        "990001",
        "Operação de teste",
        "Art. 11, X",
        "Domicílio do adquirente",
        (2027, 1, 1),
        vec![Documento::Nfe],
    );
    assert!(!custom.vigente(dia("2026-12-31")));
    assert!(custom.vigente(dia("2027-01-01")));
}

#[cfg(feature = "serde")]
#[test]
fn carrega_os_quatro_jsons_cff_sem_ponto_flutuante() {
    let class_trib_json = r#"[
      {
        "Cst": "200",
        "NomeCst": "Alíquota reduzida",
        "IndExigeTrib": true,
        "IndMonofasica": false,
        "IndReducaoAliq": true,
        "IndDiferimento": false,
        "IndReducaoBc": false,
        "IndTransferenciaCred": false,
        "IndCredPresIbsZfm": false,
        "IndAjusteCompet": false,
        "DthPublicacao": "2026-12-23T00:00:00",
        "DthIniVig": "2026-01-01",
        "DthFimVig": "2032-12-31",
        "ClassificacoesTributarias": [
          {
            "CodClassTrib": "200034",
            "Cst": "200",
            "NomeClassTrib": "Alimentos destinados ao consumo humano",
            "NomeReduzido": "Alimentos Anexo VII",
            "TexUrlLegislacao": "https://www.planalto.gov.br/ccivil_03/leis/lcp/lcp214.htm#art135",
            "NroAnexo": 7,
            "TipoAliq": 1,
            "PercRedIbs": 60.0,
            "PercRedCbs": 12.34565,
            "IndTribRegular": false,
            "IndPermiteCredPres": true,
            "IndMonoVal": false,
            "IndMonoRetem": false,
            "IndMonoRet": false,
            "IndMonoDif": false,
            "IndPbioDiferenca": false,
            "IndEstornoCred": false,
            "TipoRbSn": 1,
            "TipoDoacao": 2,
            "IndNfe": true,
            "IndNfce": true,
            "DthIniVig": "2026-01-01",
            "DthFimVig": null
          }
        ]
      },
      {
        "Cst": "620",
        "NomeCst": "Tributação monofásica",
        "IndExigeTrib": false,
        "IndMonofasica": true,
        "ClassificacoesTributarias": [
          {
            "CodClassTrib": "620005",
            "NomeClassTrib": "Monofasia com diferimento",
            "TipoAliq": 4,
            "PercRedIbs": 0,
            "PercRedCbs": 0,
            "IndMonoVal": 1,
            "IndMonoDif": 1,
            "IndNfe": 1,
            "DthIniVig": "2026-01-01"
          }
        ]
      }
    ]"#;

    let cred_pres_json = r#"[
      {
        "Codigo": "03",
        "Descricao": "Aquisição de resíduos sólidos",
        "DispositivoLegal": "Art. 170",
        "ApropriaDfe": false,
        "ApropriaEvento": true,
        "DeduzCredPres": false,
        "DeclaraPagamento": false,
        "AplicavelCbs": true,
        "AplicavelIbs": true,
        "PAliqCredPresCbs": 7.0,
        "PAliqCredPresIbs": "7,5%",
        "DthIniVigCbs": "2027-01-01",
        "DthIniVigIbs": "2029-01-01",
        "IndNfe": true
      }
    ]"#;

    let anexos_json = r#"[
      {
        "CodIntProdServ": "1001",
        "NroAnexo": 7,
        "DescAnexo": "Alimentos",
        "NroItemAnexoLei": "1",
        "DescItemAnexo": "Queijos maturados",
        "CodNcmNbs": "0406.90",
        "TipoCodigo": "NCM",
        "DescCondicao": "Consumo humano",
        "DescExcecao": "Exceto queijos fundidos",
        "DthIniVig": "2026-01-01",
        "DthFimVig": "2030-12-31"
      },
      {
        "NroAnexo": 2,
        "DescAnexo": "Educação",
        "NroItemAnexoLei": "1",
        "DescItemAnexo": "Ensino superior",
        "CodNcmNbs": "122031000",
        "TipoCodigo": "NBS",
        "DthIniVig": "2026-01-01"
      }
    ]"#;

    let ind_oper_json = r#"[
      {
        "Codigo": "010104",
        "Nome": "Retirada FOB",
        "DispositivoLegal": "Art. 11, I",
        "Local": "Local de retirada",
        "LocalFornecedor": "Estabelecimento",
        "CaracteristicaFornecedor": "Contribuinte",
        "DthPublicacao": "2026-10-01",
        "DthIniVig": "2026-01-01",
        "IndNfe": true
      }
    ]"#;

    let catalogo = CatalogoTributario::de_cff_json(
        class_trib_json,
        Some(cred_pres_json),
        Some(anexos_json),
        Some(ind_oper_json),
    )
    .unwrap();

    // Verifica parsing exato sem float (60.0 -> 600_000, 12.34565 -> arredonda para 123_457).
    let c = catalogo
        .classificar("200", "200034", dia("2027-03-01"))
        .unwrap();
    assert_eq!(c.reducao_ibs, Rate4(600_000));
    assert_eq!(c.reducao_cbs, Rate4(123_457));
    assert_eq!(c.nome_reduzido.as_deref(), Some("Alimentos Anexo VII"));
    assert_eq!(c.nro_anexo, Some(7));
    assert_eq!(
        c.url_legislacao.as_deref(),
        Some("https://www.planalto.gov.br/ccivil_03/leis/lcp/lcp214.htm#art135")
    );
    assert_eq!(c.tipo_aliquota, TipoAliquota::Padrao);
    assert!(c.aceita(Documento::Nfe));
    assert!(c.aceita(Documento::Nfce));
    assert_eq!(
        catalogo.regra(c, Grupo::CreditoPresumidoOperacao),
        Regra::Permite
    );

    // Vigência no nível do CST recusa data posterior a DthFimVig (2032-12-31).
    assert!(matches!(
        catalogo.classificar("200", "200034", dia("2033-01-01")),
        Err(Erro::CatalogoForaDeVigencia { .. })
    ));

    // Reconciliação de IndMonoVal -> MonofasiaPadrao e IndMonoDif -> MonofasiaDiferimento.
    let mono = catalogo
        .classificar("620", "620005", dia("2027-03-01"))
        .unwrap();
    assert_eq!(catalogo.regra(mono, Grupo::IbsCbsMono), Regra::Exige);
    assert_eq!(catalogo.regra(mono, Grupo::MonofasiaPadrao), Regra::Exige);
    assert_eq!(
        catalogo.regra(mono, Grupo::MonofasiaDiferimento),
        Regra::Exige
    );

    // Crédito presumido carregado do JSON.
    let cp = catalogo.credito_presumido("03").unwrap();
    assert_eq!(
        cp.percentual_cbs_tipado(),
        Some(PercentualCredPres::Fixo(Rate4(70_000)))
    );
    assert_eq!(
        cp.percentual_ibs_tipado(),
        Some(PercentualCredPres::Fixo(Rate4(75_000)))
    );
    assert!(cp.vigente(Tributo::Cbs, dia("2027-01-01")));
    assert!(!cp.vigente(Tributo::IbsUf, dia("2028-12-31")));
    assert!(cp.vigente(Tributo::IbsUf, dia("2029-01-01")));

    // Anexos NCM e NBS carregados do JSON, com vigência e exceção.
    let queijos = catalogo.anexos_por_ncm("04069010", dia("2027-03-01"));
    assert_eq!(queijos.len(), 1);
    assert_eq!(queijos[0].nro_anexo, 7);
    assert_eq!(
        queijos[0].desc_excecao.as_deref(),
        Some("Exceto queijos fundidos")
    );
    assert!(
        catalogo
            .anexos_por_ncm("04069010", dia("2031-01-01"))
            .is_empty()
    );
    let nbs = catalogo.anexos_por_nbs("122031000", dia("2027-03-01"));
    assert_eq!(nbs.len(), 1);
    assert_eq!(nbs[0].nro_anexo, 2);

    // cIndOp carregado do JSON.
    let ind = catalogo
        .indicador_operacao_vigente("010104", dia("2027-03-01"))
        .unwrap();
    assert_eq!(ind.nome, "Retirada FOB");
    assert!(ind.aceita(Documento::Nfe));
    assert_eq!(ind.publicacao, Some((2026, 10, 1)));
}

#[cfg(feature = "serde")]
#[test]
fn rejeita_percentual_invalido_no_json_cff() {
    let json_invalido = r#"[{
      "Cst": "200",
      "NomeCst": "Reduzida",
      "ClassificacoesTributarias": [{
        "CodClassTrib": "200001",
        "NomeClassTrib": "Teste",
        "PercRedIbs": 150.5,
        "DthIniVig": "2026-01-01"
      }]
    }]"#;
    assert!(matches!(
        CatalogoTributario::de_cff_json(json_invalido, None, None, None),
        Err(Erro::JsonCffInvalido(_))
    ));
}
