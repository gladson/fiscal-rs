//! INI de MDF-e e de eventos -> tipos -> XML do montador oficial -> XSD 3.00.
#![cfg(feature = "mdfe")]

mod comum;

use comum::ASSINATURA;
use fiscal_ini::{mdfe_ini_to_xml, parse_mdfe_evento_ini, parse_mdfe_ini};
use fiscal_mdfe::types::Modal;
use fiscal_mdfe::{MDFE_NAMESPACE, build_mdfe_event_xml};
use fiscal_xsd::{XsdSchema, schemas};

const RODO: &str = include_str!("fixtures/mdfe_rodoviario.ini");
const OUTROS: &str = include_str!("fixtures/mdfe_outros_modais.ini");

fn conferir(schema: &XsdSchema, xml: &str) {
    if let Err(erros) = schema.validate(xml) {
        panic!("{erros:#?}\n{xml}");
    }
}

/// O leiaute deixa o conteúdo do modal e do evento fora da validação do envelope. Por isso o
/// elemento interno passa pelo XSD dele, à parte.
fn conferir_interno(schema: &XsdSchema, xml: &str, tag: &str) {
    let inicio = xml.find(&format!("<{tag}>")).expect("elemento interno");
    let fecho = format!("</{tag}>");
    let fim = xml.find(&fecho).expect("fecho do elemento") + fecho.len();
    let interno = xml[inicio..fim].replacen(
        &format!("<{tag}>"),
        &format!("<{tag} xmlns=\"{MDFE_NAMESPACE}\">"),
        1,
    );
    conferir(schema, &interno);
}

fn validar(ini: &str, modal: &XsdSchema, tag: &str) -> String {
    let xml = mdfe_ini_to_xml(ini).unwrap_or_else(|e| panic!("{e}"));
    let qr = "<infMDFeSupl><qrCodMDFe>https://dfe-portal.svrs.rs.gov.br/mdfe/qrCode?chMDFe=\
        43260612345678000195580010000001231000000010&amp;tpAmb=2</qrCodMDFe></infMDFeSupl>";
    let assinado = xml.replace("</MDFe>", &format!("{qr}{ASSINATURA}</MDFe>"));
    conferir(schemas::mdfe(), &assinado);
    conferir_interno(modal, &xml, tag);
    xml
}

#[test]
fn rodoviario_completo_vira_xml_valido() {
    let dados = parse_mdfe_ini(RODO).unwrap_or_else(|e| panic!("{e}"));
    let Modal::Rodo(rodo) = &dados.modal else {
        panic!("deveria ser rodoviário");
    };
    assert_eq!(rodo.veic_tracao.placa, "ABC1D23");
    let antt = rodo.inf_antt.as_ref().unwrap();
    assert_eq!(antt.inf_pag[0].comp.len(), 2);
    assert_eq!(antt.vale_ped.as_ref().unwrap().disp[0].v_vale_ped, "45.50");
    assert_eq!(dados.inf_doc.inf_mun_descarga.len(), 2);

    let xml = validar(RODO, schemas::mdfe_rodo(), "rodo");
    for trecho in [
        "<cMDF>00000001</cMDF>",
        "<dhEmi>2026-06-04T09:30:00-03:00</dhEmi>",
        "<qtdParcial>250.5000</qtdParcial>",
        "<latitude>-25.428400</latitude>",
        "<nLacre>UC-1</nLacre>",
        "<vCarga>15000.00</vCarga>",
        "<qCarga>1200.5000</qCarga>",
        "<infCpl>Carga fragil; nao empilhar</infCpl>",
    ] {
        assert!(xml.contains(trecho), "falta {trecho}\n{xml}");
    }
}

#[test]
fn demais_modais_viram_xml_valido() {
    let aereo = "\n[aereo]\nnac=PT\nmatr=ABCD\nnVoo=AB1234\ncAerEmb=SBPA\ncAerDes=SBGR\n\
        dVoo=05/06/2026\n";
    let xml = validar(&format!("{OUTROS}{aereo}"), schemas::mdfe_aereo(), "aereo");
    assert!(xml.contains("<vCarga>0.29</vCarga>"), "{xml}");
    assert!(xml.contains("<qCarga>1.1000</qCarga>"), "{xml}");

    let aquaviario = "\n[aquav]\nirin=PP1234\ntpEmb=01\ncEmbar=EMB1\nxEmbar=Lagoa\nnViag=77\n\
        cPrtEmb=BRPOA\ncPrtDest=BRSSZ\ntpNav=1\nMMSI=123456789\n\
        [infTermCarreg001]\ncTermCarreg=T1\nxTermCarreg=Terminal Norte\n\
        [infTermDescarreg001]\ncTermDescarreg=T2\nxTermDescarreg=Terminal Sul\n\
        [infEmbComb001]\ncEmbComb=B1\nxBalsa=Balsa Um\n\
        [infUnidCargaVazia001]\nidUnidCargaVazia=CONT9\ntpUnidCargaVazia=1\n\
        [infUnidTranspVazia001]\nidUnidTranspVazia=ABC1D23\ntpUnidTranspVazia=1\n";
    let ini = format!("{}{aquaviario}", OUTROS.replace("modal=2", "modal=3"));
    validar(&ini, schemas::mdfe_aquav(), "aquav");

    let ferroviario = "\n[ferrov]\nxPref=T-88\ndhTrem=04/06/2026 12:00:00\nxOri=POA\n\
        xDest=GRU\nqVag=2\n\
        [vag001]\npesoBC=20,5\npesoR=21\ntpVag=HFE\nserie=ABC\nnVag=1001\nnSeq=1\nTU=19,250\n\
        [vag002]\npesoBC=20,5\npesoR=21\nserie=ABC\nnVag=1002\nTU=19\n";
    let ini = format!("{}{ferroviario}", OUTROS.replace("modal=2", "modal=4"));
    let xml = validar(&ini, schemas::mdfe_ferrov(), "ferrov");
    assert!(xml.contains("<dhTrem>2026-06-04T12:00:00-03:00</dhTrem>"));
    assert!(xml.contains("<TU>19.250</TU>"), "{xml}");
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
fn erro_aponta_secao_chave_e_linha() {
    for (de, para, onde, motivo) in [
        (
            "vParcela=1120,50",
            "vParcela=1120,505",
            "[infPrazo001001].vParcela",
            "valor decimal",
        ),
        (
            "chNFe=43260312345678000195550010000001231123456780",
            "chNFe=4326",
            "[infNFe001001].chNFe",
            "",
        ),
        (
            "qNFe=1",
            "qNFe=2",
            "[tot].qNFe",
            "o arquivo tem 1 documentos deste tipo",
        ),
        ("tara=8000", "tara=oito", "[veicTracao].tara", ""),
        (
            "xProd=Autopecas",
            "xProduto=Autopecas",
            "[prodPred].xProd",
            "chave obrigatória ausente ou vazia",
        ),
        (
            "cMDF=1",
            "cMDF=1\ncDV=x",
            "[ide].cDV",
            "o dígito verificador da chave de acesso é",
        ),
    ] {
        let (ini, linha) = trocar(RODO, de, para);
        let erro = parse_mdfe_ini(&ini).unwrap_err();
        let texto = erro.to_string();
        assert!(texto.starts_with(onde), "{texto}");
        assert!(texto.contains(motivo), "{texto}");
        let esperada = match para {
            "cMDF=1\ncDV=x" => linha + 1,
            // Chave ausente aponta o começo da seção.
            "xProduto=Autopecas" => linha - 2,
            _ => linha,
        };
        assert_eq!(erro.linha, esperada, "{texto}");
    }
}

#[test]
fn erro_de_secao_ausente_orfa_ou_ambigua() {
    let erro = |ini: &str| parse_mdfe_ini(ini).unwrap_err();
    assert_eq!(
        erro(&RODO.replace("[moto001]", "[moto001x]")).secao,
        "veicTracao"
    );
    // Lacre de uma unidade de transporte que não existe.
    let orfao = format!("{RODO}\n[lacUnidTransp001001002001]\nnLacre=1\n");
    assert_eq!(erro(&orfao).secao, "lacUnidTransp001001002001");
    // O CT-e e a NF-e de mesmo índice disputariam o produto perigoso.
    let (ambiguo, _) = trocar(
        RODO,
        "[infUnidTransp001001001]",
        "[infCTe001001]\nchCTe=43260312345678000195570010000004561123456781\n\
         [infUnidTransp001001001]",
    );
    let texto = erro(&ambiguo).to_string();
    assert!(
        texto.contains("serve a [infCTe001001] e a [infNFe001001]"),
        "{texto}"
    );
}

const CABECALHO: &str = "[EVENTO]\nidLote=\n[EVENTO001]\ncOrgao=43\ntpAmb=2\n\
    CNPJCPF=12345678000195\nchMDFe=43260612345678000195580010000001231000000010\n\
    dhEvento=04/06/2026 10:30:00\nnSeqEvento=1\nversaoEvento=3.00\n";

const PAGAMENTO: &str = "[infPag001]\nxNome=Aurora\nCNPJCPF=98765432000198\nvContrato=1620,50\n\
    indPag=0\n[Comp001001]\ntpComp=04\nvComp=1620,50\n[infBanc001]\ncodBanco=001\n\
    codAgencia=1234\n";

#[test]
fn os_sete_eventos_viram_xml_valido() {
    let prot = "nProt=943260000000001";
    let casos = [
        (
            "110111",
            format!("{prot}\nxJust=Manifesto emitido com dados errados\n"),
            "evCancMDFe",
            schemas::mdfe_ev_canc(),
        ),
        (
            "110112",
            format!("{prot}\ndtEnc=05/06/2026\ncUF=41\ncMun=4106902\n"),
            "evEncMDFe",
            schemas::mdfe_ev_enc(),
        ),
        (
            "110114",
            "xNome=Lauro Prado\nCPF=12345678909\n".to_owned(),
            "evIncCondutorMDFe",
            schemas::mdfe_ev_inc_condutor(),
        ),
        (
            "110115",
            format!(
                "{prot}\ncMunCarrega=4314902\nxMunCarrega=Porto Alegre\n[infDoc0001]\n\
                 cMunDescarga=4106902\nxMunDescarga=Curitiba\n\
                 chNFe=43260312345678000195550010000001231123456780\n"
            ),
            "evIncDFeMDFe",
            schemas::mdfe_ev_inc_dfe(),
        ),
        (
            "110116",
            format!("{prot}\n[infViagens]\nqtdViagens=3\nnroViagem=1\n{PAGAMENTO}"),
            "evPagtoOperMDFe",
            schemas::mdfe_ev_pagto_oper(),
        ),
        (
            "110117",
            format!("{prot}\n"),
            "evConfirmaServMDFe",
            schemas::mdfe_ev_confirma_serv(),
        ),
        (
            "110118",
            format!("{prot}\n{PAGAMENTO}"),
            "evAlteracaoPagtoServMDFe",
            schemas::mdfe_ev_alteracao_pagto(),
        ),
    ];
    for (tipo, resto, tag, schema) in casos {
        let ini = format!("{CABECALHO}tpEvento={tipo}\n{resto}");
        let evento = parse_mdfe_evento_ini(&ini).unwrap_or_else(|e| panic!("{tipo}: {e}"));
        let xml = build_mdfe_event_xml(&evento).unwrap();
        assert!(xml.contains("<dhEvento>2026-06-04T10:30:00-03:00</dhEvento>"));
        let assinado = xml.replace("</eventoMDFe>", &format!("{ASSINATURA}</eventoMDFe>"));
        conferir(schemas::mdfe_evento(), &assinado);
        conferir_interno(schema, &xml, tag);
    }
}

#[test]
fn erro_de_evento() {
    let erro = |resto: &str| {
        parse_mdfe_evento_ini(&format!("{CABECALHO}{resto}"))
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        erro("tpEvento=999999\n"),
        "[EVENTO001].tpEvento (linha 11): tipo de evento sem suporte"
    );
    assert_eq!(
        erro("tpEvento=110117\nnProt=943260000000001\nxJust=sobra\n"),
        "[EVENTO001].xJust (linha 13): chave não reconhecida ou sem suporte nesta seção"
    );
    let segundo = "tpEvento=110117\nnProt=943260000000001\n[EVENTO002]\ntpEvento=110117\n";
    assert!(erro(segundo).contains("um evento por arquivo"));
}
