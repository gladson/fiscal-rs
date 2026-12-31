//! INI de NFS-e -> tipos -> XML do montador oficial -> XSD nacional 1.02.
#![cfg(all(feature = "nfse", feature = "nfse-mun"))]

use fiscal_ini::{
    CancelamentoNfse, nfse_nacional_ini_to_xml, parse_nfse_cancelamento_ini,
    parse_nfse_municipal_ini, parse_nfse_nacional_ini,
};
use fiscal_nfse::nfse_102::{Documento, TotTrib};

const NACIONAL: &str = include_str!("fixtures/nfse_nacional.ini");
const GRUPOS: &str = include_str!("fixtures/nfse_nacional_grupos.ini");
const MUNICIPAL: &str = include_str!("fixtures/nfse_municipal.ini");
const CHAVE: &str = "35503082212345678000195000000000001526080000000012";

fn validar(xml: &str) {
    if let Err(erros) = fiscal_xsd::schemas::dps_102().validate(xml) {
        panic!("{erros:#?}\n{xml}");
    }
}

fn gerar(ini: &str) -> String {
    let xml = nfse_nacional_ini_to_xml(ini).unwrap_or_else(|e| panic!("{e}"));
    validar(&xml.xml);
    xml.xml
}

fn erro(ini: &str) -> String {
    parse_nfse_nacional_ini(ini).unwrap_err().to_string()
}

#[test]
fn dps_nacional_vira_xml_valido() {
    let lido = parse_nfse_nacional_ini(NACIONAL).unwrap_or_else(|e| panic!("{e}"));
    assert!(lido.substituicao.is_none());
    let dps = lido.dps;
    assert_eq!(dps.prest.im.as_deref(), Some("44556678"));
    assert_eq!(dps.serv.c_trib_nac, "010701");
    assert_eq!(dps.valores.v_serv, "1500.00");
    assert!(matches!(dps.interm.unwrap().doc, Documento::Cpf(d) if d == "12345678909"));

    let gerado = nfse_nacional_ini_to_xml(NACIONAL).unwrap();
    validar(&gerado.xml);
    assert!(gerado.xml.contains(&format!("Id=\"{}\"", gerado.id)));
    for trecho in [
        "<dhEmi>2026-08-12T16:20:00-03:00</dhEmi>",
        "<dCompet>2026-08-12</dCompet>",
        "<xDescServ>Suporte tecnico; contrato 88 = mensal</xDescServ>",
        "<cNBS>115021000</cNBS>",
        "<pAliq>5.00</pAliq>",
        "<NIF>PT501442600</NIF>",
        "<vRetIRRF>21.00</vRetIRRF>",
        "<vTotTribEst>0.00</vTotTribEst>",
        "<pDifCBS>10.00</pDifCBS>",
        "<xItemPed>10</xItemPed>",
        "<indDest>1</indDest>",
    ] {
        assert!(
            gerado.xml.contains(trecho),
            "falta {trecho}\n{}",
            gerado.xml
        );
    }
}

#[test]
fn grupos_opcionais_e_substituicao_viram_xml_valido() {
    let xml = gerar(GRUPOS);
    for trecho in [
        "<chSubstda>51034032212345678000195000000000001526080000000012</chSubstda>",
        "<dhEmi>2026-09-01T08:00:00-04:00</dhEmi>",
        "<cNaoNIF>1</cNaoNIF>",
        "<tpMoeda>220</tpMoeda>",
        "<inscImobFisc>12345</inscImobFisc>",
        "<dtFim>2026-08-05</dtFim>",
        "<xDoc>Material aplicado</xDoc>",
        "<tpSusp>1</tpSusp>",
        "<pTotTribSN>6.00</pTotTribSN>",
    ] {
        assert!(xml.contains(trecho), "falta {trecho}\n{xml}");
    }
}

#[test]
fn locacao_de_imovel_vira_xml_valido() {
    let imovel = "[gIBSCBS]\nCST=000\ncClassTrib=000001\n\
        [gRefNFSe01]\nrefNFSe=35503082212345678000195000000000001526080000000012\n\
        [Imovel]\ncMun=3550308\npCopropriedade=50\nvTotOper=3000,00\ndVencOrig=10/08/2026\n\
        [gUnidImob01]\ninscImobFisc=998\nCEP=01310100\nxLgr=Rua A\nnro=1\nxBairro=Centro\n\
        [gUnidImob02]\ncCIB=12345678\n";
    let xml = gerar(&NACIONAL.replace("[gIBSCBS]\nCST=000\ncClassTrib=000001\n", imovel));
    assert!(
        xml.contains("<pCopropriedade>50.00</pCopropriedade>"),
        "{xml}"
    );
    assert_eq!(xml.matches("<gUnidImob>").count(), 2);
}

#[test]
fn modos_do_total_de_tributos() {
    let valores = "vTotTribFed=188,30\nvTotTribEst=0\nvTotTribMun=70,00";
    for (modo, esperado) in [
        ("indTotTrib=0", TotTrib::Indicador("0".into())),
        (
            "pTotTribFed=12,5\npTotTribEst=0\npTotTribMun=5",
            TotTrib::Percentuais {
                p_tot_trib_fed: "12.50".into(),
                p_tot_trib_est: "0.00".into(),
                p_tot_trib_mun: "5.00".into(),
            },
        ),
    ] {
        let ini = NACIONAL.replace(valores, modo);
        gerar(&ini);
        let dps = parse_nfse_nacional_ini(&ini).unwrap().dps;
        assert_eq!(dps.valores.trib.unwrap().tot_trib, Some(esperado));
    }
    let dois = NACIONAL.replace(valores, &format!("{valores}\nindTotTrib=0"));
    assert!(erro(&dois).contains("informe um só modo"));
}

/// Troca a primeira ocorrência e devolve o número da linha trocada.
fn trocar(ini: &str, de: &str, para: &str) -> (String, usize) {
    let posicao = ini
        .find(de)
        .unwrap_or_else(|| panic!("{de} não está no arquivo"));
    let linha = ini[..posicao].matches('\n').count() + 1;
    (ini.replacen(de, para, 1), linha)
}

#[test]
fn endereco_no_exterior_vira_xml_valido() {
    let exterior = "<end><endExt><cPais>PT</cPais><cEndPost>1200-093</cEndPost>\
        <xCidade>Lisboa</xCidade><xEstProvReg>Lisboa</xEstProvReg></endExt>\
        <xLgr>Rua do Carmo</xLgr><nro>8</nro><xBairro>Chiado</xBairro></end>";
    let xml = gerar(NACIONAL);
    let (_, destinatario) = xml.split_once("<dest>").unwrap();
    assert!(destinatario.contains(exterior), "{xml}");

    // O mesmo endereço no tomador, com os nomes do leiaute.
    let ini = NACIONAL
        .replace(
            "Endereco=Avenida do Parque\nNumero=1000\nComplemento=Sala 4\nBairro=Centro\n\
             CodigoMunicipio=3509502\nCEP=13010-000\n",
            "xLgr=Rua do Carmo\nnro=8\nxBairro=Chiado\ncPais=PT\ncEndPost=1200-093\n\
             xCidade=Lisboa\nxEstProvReg=Lisboa\n",
        )
        .replace("CNPJCPF=98.765.432/0001-98", "NIF=PT999888777");
    let xml = gerar(&ini);
    let (tomador, _) = xml.split_once("</toma>").unwrap();
    assert!(tomador.contains(exterior), "{xml}");
}

#[test]
fn valores_entre_zero_e_um_viram_xml_valido() {
    let xml = gerar(&NACIONAL.replace("vTotTribMun=70,00", "vTotTribMun=0,5"));
    assert!(xml.contains("<vTotTribMun>0.50</vTotTribMun>"), "{xml}");
    let percentuais = "pTotTribFed=0,99\npTotTribEst=0,01\npTotTribMun=0,5";
    let xml = gerar(&NACIONAL.replace(
        "vTotTribFed=188,30\nvTotTribEst=0\nvTotTribMun=70,00",
        percentuais,
    ));
    assert!(xml.contains("<pTotTribEst>0.01</pTotTribEst>"), "{xml}");
}

#[test]
fn erro_nacional_aponta_secao_chave_e_linha() {
    for (de, para, onde, motivo) in [
        (
            "ValorServicos=1500,00",
            "ValorServicos=mil",
            "[Valores].ValorServicos",
            "valor decimal inválido",
        ),
        (
            "ItemListaServico=01.07.01",
            "ItemListaServico=1.07",
            "[Servico].ItemListaServico",
            "o código de tributação nacional tem 6 dígitos",
        ),
        (
            "Competencia=12/08/2026",
            "Competencia=32/08/2026",
            "[IdentificacaoRps].Competencia",
            "data inválida",
        ),
        ("tribISSQN=1", "tribISSQN=7", "[tribMun].tribISSQN", ""),
        (
            "xPed=PC-778",
            "xPedido=PC-778",
            "[InformacoesComplementares].xPedido",
            "chave não reconhecida",
        ),
        (
            "cIndOp=100101",
            "cIndOp=1001",
            "[IBSCBSDPS].cIndOp",
            "o montador oficial recusou o valor",
        ),
        (
            "xEstProvReg=Lisboa",
            "xEstProvReg=",
            "[Destinatario].xEstProvReg",
            "chave obrigatória ausente ou vazia",
        ),
        (
            "CodigoPais=PT",
            "CodigoPais=PT\nCEP=13010000",
            "[Destinatario]",
            "informe o endereço no Brasil ou no exterior, não os dois",
        ),
    ] {
        let (ini, linha) = trocar(NACIONAL, de, para);
        let erro = parse_nfse_nacional_ini(&ini).unwrap_err();
        let texto = erro.to_string();
        assert!(texto.starts_with(onde), "{texto}");
        assert!(texto.contains(motivo), "{texto}");
        if erro.chave.is_some() {
            let extra = para.matches('\n').count();
            assert_eq!(erro.linha, linha + extra, "{texto}");
        }
    }
}

#[test]
fn erro_quando_o_mesmo_campo_vem_com_dois_nomes() {
    let (ini, linha) = trocar(
        NACIONAL,
        "ValorServicos=1500,00",
        "ValorServicos=1500,00\nvServ=1500,00",
    );
    assert_eq!(
        erro(&ini),
        format!(
            "[Valores].vServ (linha {}): mesmo campo de ValorServicos",
            linha + 1
        )
    );
}

#[test]
fn destinatario_exige_indicador() {
    let (ini, _) = trocar(NACIONAL, "indDest=1", "indDest=");
    assert!(erro(&ini).ends_with("obrigatória com [Destinatario]"));
}

#[test]
fn secao_municipal_recusa_o_que_e_so_do_nacional() {
    let ini = format!("{MUNICIPAL}\n[tribMun]\ntribISSQN=1\n");
    let erro = parse_nfse_municipal_ini(&ini).unwrap_err();
    assert_eq!(erro.secao, "tribMun");
}

#[test]
fn rps_municipal_preenche_a_entrada_do_provedor() {
    let lido = parse_nfse_municipal_ini(MUNICIPAL).unwrap_or_else(|e| panic!("{e}"));
    let (emitente, rps) = (lido.emitente, lido.rps);
    assert_eq!(emitente.cnpj, "12345678000195");
    assert!(emitente.optante_simples);
    assert_eq!(emitente.endereco.unwrap().cep, "30110000");
    assert_eq!((rps.numero, rps.serie.as_str(), rps.tipo), (312, "A", 1));
    assert_eq!(rps.data_emissao, "2026-06-05T11:00:00-03:00");
    assert_eq!(rps.competencia.as_deref(), Some("2026-06-01"));
    assert_eq!(rps.regime_especial_tributacao.as_deref(), Some("6"));
    assert!(!rps.incentivador_cultural);
    assert!(!rps.intermediario.unwrap().iss_retido);
    let s = rps.servico;
    assert_eq!(s.valor_centavos, 150_000);
    // 0,29 é o caso clássico em que a conta com ponto flutuante perde um centavo.
    assert_eq!(s.valor_deducoes_centavos, 29);
    assert_eq!(s.aliquota_iss.as_deref(), Some("2.50"));
    assert!(s.iss_retido);
    assert_eq!(s.cnae.as_deref(), Some("6209100"));
    assert_eq!(s.valor_ir_centavos, 2_250);
    assert_eq!(s.c_class_trib.as_deref(), Some("000001"));
    assert_eq!(s.ibscbs.unwrap().cst.as_deref(), Some("000"));
    assert_eq!(s.construcao_civil.unwrap().art.as_deref(), Some("1234"));
}

#[test]
fn erro_municipal_aponta_secao_chave_e_linha() {
    for (de, para, onde) in [
        ("Aliquota=2,5", "Aliquota=250", "[Valores].Aliquota"),
        ("ISSRetido=1", "ISSRetido=talvez", "[Valores].ISSRetido"),
        (
            "MunicipioIncidencia=3106200",
            "MunicipioIncidencia=310620",
            "[Servico].MunicipioIncidencia",
        ),
    ] {
        let (ini, linha) = trocar(MUNICIPAL, de, para);
        let erro = parse_nfse_municipal_ini(&ini).unwrap_err().to_string();
        assert!(
            erro.starts_with(&format!("{onde} (linha {linha}): ")),
            "{erro}"
        );
    }
}

#[test]
fn cancelamento_municipal() {
    let ini = "[CancelarNFSe]\nNumeroNFSe=2026000000312\nCodCancelamento=2\n\
        MotCancelamento=Servico nao prestado\nCodVerificacao=AB12\nCodMunicipio=3106200\n";
    let CancelamentoNfse::Municipal { dados, c_mun } = parse_nfse_cancelamento_ini(ini).unwrap()
    else {
        panic!("deveria ser municipal");
    };
    assert_eq!(dados.numero_nfse, "2026000000312");
    assert_eq!(dados.codigo_motivo.as_deref(), Some("2"));
    assert_eq!(c_mun.as_deref(), Some("3106200"));
}

#[test]
fn cancelamento_nacional_vira_evento_valido() {
    let ini = format!(
        "[CancelarNFSe]\nChaveNFSe={CHAVE}\ntpAmb=2\nverAplic=ERP-7.2\n\
         dhEvento=13/08/2026 09:00:00\nCNPJCPF=12345678000195\nCodCancelamento=1\n\
         MotCancelamento=Erro na emissao da nota\n"
    );
    let CancelamentoNfse::Nacional(pedido) = parse_nfse_cancelamento_ini(&ini).unwrap() else {
        panic!("deveria ser nacional");
    };
    let xml = fiscal_nfse::evento_102::build_evento_xml(&pedido).unwrap();
    assert!(xml.contains("<e101101>"), "{xml}");
    if let Err(erros) = fiscal_xsd::schemas::nfse_102::evento().validate(&xml) {
        panic!("{erros:#?}\n{xml}");
    }

    let curta = ini.replace(CHAVE, "123");
    assert_eq!(
        parse_nfse_cancelamento_ini(&curta).unwrap_err().to_string(),
        "[CancelarNFSe].ChaveNFSe (linha 2): a chave da NFS-e nacional tem 50 dígitos"
    );
    // O número da nota é do cancelamento municipal; aqui ele não pode sumir.
    let sobra = format!("{ini}NumeroNFSe=15\n");
    let erro = parse_nfse_cancelamento_ini(&sobra).unwrap_err();
    assert_eq!(erro.chave.as_deref(), Some("NumeroNFSe"));
}
