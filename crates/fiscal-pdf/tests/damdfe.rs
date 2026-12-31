//! DAMDFE em folha A4.

mod common;

use common::Pdf;
use fiscal_pdf::*;

const CHAVE: &str = "43260612345678000190580010000001231000000014";

/// O que muda de um manifesto para outro.
struct Manifesto {
    modal: u8,
    ambiente: u8,
    tp_emis: u8,
    protocolo: bool,
    inf_modal: String,
    documentos: String,
}

impl Manifesto {
    fn rodoviario() -> Self {
        Self {
            modal: 1,
            ambiente: 1,
            tp_emis: 1,
            protocolo: true,
            inf_modal: "<rodo><infANTT><RNTRC>12345678</RNTRC>\
                <infCIOT><CIOT>123456789012</CIOT><CNPJ>12345678000190</CNPJ></infCIOT>\
                <valePed><disp><CNPJForn>11222333000181</CNPJForn><CNPJPg>99888777000166</CNPJPg>\
                <nCompra>1234567890</nCompra><vValePed>45.50</vValePed></disp></valePed>\
                <infContratante><xNome>Embarcador Brasil &amp; Cia</xNome><CNPJ>11222333000181</CNPJ></infContratante>\
                </infANTT><veicTracao><placa>ABC1D23</placa><tara>8000</tara>\
                <condutor><xNome>João da Silva</xNome><CPF>12345678909</CPF></condutor>\
                <condutor><xNome>Maria Aparecida</xNome><CPF>98765432100</CPF></condutor>\
                <tpRod>03</tpRod><tpCar>00</tpCar><UF>RS</UF></veicTracao>\
                <veicReboque><placa>XYZ4E56</placa><tara>5000</tara><capKG>30000</capKG>\
                <prop><CNPJ>99888777000166</CNPJ><RNTRC>11223344</RNTRC><xNome>Reboques Ltda</xNome><tpProp>2</tpProp></prop>\
                <tpCar>02</tpCar><UF>SC</UF></veicReboque></rodo>"
                .into(),
            documentos: "<infMunDescarga><cMunDescarga>4205407</cMunDescarga><xMunDescarga>Florianópolis</xMunDescarga>\
                <infCTe><chCTe>43260612345678000190570010000001231123456780</chCTe>\
                <infUnidTransp><tpUnidTransp>1</tpUnidTransp><idUnidTransp>ABC1D23</idUnidTransp>\
                <infUnidCarga><tpUnidCarga>1</tpUnidCarga><idUnidCarga>MSKU1234567</idUnidCarga></infUnidCarga></infUnidTransp>\
                <peri><nONU>1203</nONU><xNomeAE>GASOLINA</xNomeAE><xClaRisco>3</xClaRisco><grEmb>II</grEmb><qTotProd>500 L</qTotProd></peri>\
                </infCTe></infMunDescarga>"
                .into(),
        }
    }

    fn modal(modal: u8, inf_modal: &str) -> Self {
        Self {
            modal,
            inf_modal: inf_modal.into(),
            ..Self::rodoviario()
        }
    }

    fn xml(&self) -> String {
        let mdfe = format!(
            "<MDFe xmlns=\"http://www.portalfiscal.inf.br/mdfe\"><infMDFe Id=\"MDFe{CHAVE}\" versao=\"3.00\">\
             <ide><cUF>43</cUF><tpAmb>{}</tpAmb><tpEmit>1</tpEmit><mod>58</mod><serie>1</serie><nMDF>123</nMDF>\
             <cMDF>00000001</cMDF><cDV>4</cDV><modal>{}</modal><dhEmi>2026-06-04T09:30:00-03:00</dhEmi><tpEmis>{}</tpEmis>\
             <procEmi>0</procEmi><verProc>1.0</verProc><UFIni>RS</UFIni><UFFim>SC</UFFim>\
             <infMunCarrega><cMunCarrega>4314902</cMunCarrega><xMunCarrega>Porto Alegre</xMunCarrega></infMunCarrega>\
             <infPercurso><UFPer>PR</UFPer></infPercurso></ide>\
             <emit><CNPJ>12345678000190</CNPJ><IE>1234567890</IE><xNome>Transportadora São Jorge Ltda</xNome>\
             <enderEmit><xLgr>Avenida Brasil</xLgr><nro>1000</nro><xBairro>Centro</xBairro><cMun>4314902</cMun>\
             <xMun>Porto Alegre</xMun><CEP>90000000</CEP><UF>RS</UF></enderEmit></emit>\
             <infModal versaoModal=\"3.00\">{}</infModal><infDoc>{}</infDoc>\
             <seg><infResp><respSeg>1</respSeg></infResp><infSeg><xSeg>Seguradora Exemplo</xSeg><CNPJ>22333444000155</CNPJ></infSeg>\
             <nApol>APOL-1</nApol><nAver>AVB001</nAver><nAver>AVB002</nAver></seg>\
             <prodPred><tpCarga>05</tpCarga><xProd>Peças automotivas</xProd><NCM>87089990</NCM>\
             <infLotacao><infLocalCarrega><CEP>90000000</CEP></infLocalCarrega><infLocalDescarrega><CEP>88000000</CEP></infLocalDescarrega></infLotacao></prodPred>\
             <tot><qCTe>1</qCTe><vCarga>15000.00</vCarga><cUnid>01</cUnid><qCarga>1200.5000</qCarga></tot>\
             <lacres><nLacre>LAC-9</nLacre></lacres><infAdic><infCpl>Carga frágil</infCpl></infAdic></infMDFe>\
             <infMDFeSupl><qrCodMDFe>https://dfe-portal.svrs.rs.gov.br/mdfe/qrCode?chMDFe={CHAVE}&amp;tpAmb=1</qrCodMDFe></infMDFeSupl></MDFe>",
            self.ambiente, self.modal, self.tp_emis, self.inf_modal, self.documentos,
        );
        if !self.protocolo {
            return mdfe;
        }
        format!(
            "<mdfeProc xmlns=\"http://www.portalfiscal.inf.br/mdfe\" versao=\"3.00\">{mdfe}<protMDFe versao=\"3.00\"><infProt>\
             <tpAmb>1</tpAmb><verAplic>RS1</verAplic><chMDFe>{CHAVE}</chMDFe><dhRecbto>2026-06-04T09:31:00-03:00</dhRecbto>\
             <nProt>943260000000001</nProt><cStat>100</cStat><xMotivo>Autorizado</xMotivo></infProt></protMDFe></mdfeProc>"
        )
    }
}

fn gerar(nome: &str, manifesto: &Manifesto, options: &DamdfeOptions) -> Pdf {
    let pdf = Pdf::ler(render_damdfe_xml(&manifesto.xml(), options).unwrap());
    if let Ok(dir) = std::env::var("PDF_DIR") {
        std::fs::write(format!("{dir}/damdfe-{nome}.pdf"), &pdf.bytes).unwrap();
    }
    pdf
}

fn confere(texto: &str, trechos: &[&str]) {
    for trecho in trechos {
        let achou = texto.lines().any(|l| l == *trecho);
        assert!(achou, "falta {trecho:?} em {texto}");
    }
}

#[test]
fn modal_rodoviario() {
    let padrao = DamdfeOptions::default();
    let paginas = gerar("rodo", &Manifesto::rodoviario(), &padrao).paginas();
    assert_eq!(paginas.len(), 1);
    assert!((paginas[0].tamanho.1 - 297.0).abs() < 0.1);
    let texto = &paginas[0].texto;
    confere(
        texto,
        &[
            "Transportadora São Jorge Ltda",
            "Modal Rodoviário de Carga",
            "58",
            "123",
            "1/1",
            "04/06/2026 09:30:00",
            "RS",
            "SC",
            "PESO TOTAL (KG)",
            "1.200,50",
            "943260000000001 - 04/06/2026 09:31:00",
            "4326 0612 3456 7800 0190 5800 1000 0001 2310 0000 0014",
            // O veículo do emitente usa o RNTRC dele, e o de terceiro, o do proprietário.
            "ABC1D23",
            "12345678",
            "XYZ4E56",
            "11223344",
            "123.456.789-09",
            "João da Silva",
            "Maria Aparecida",
            "99.888.777/0001-66",
            "1234567890",
            "45,50",
            "123456789012",
            "Embarcador Brasil & Cia",
            "CT-e  4326 0612 3456 7800 0190 5700 1000 0001 2311 2345 6780",
            "Florianópolis",
            "Rodoviário Tração ABC1D23",
            "Container MSKU1234567",
            "Carga frágil",
            "Porto Alegre",
            "PR",
            "R$ 15.000,00",
            "LAC-9",
            "Peças automotivas",
            "Carga geral",
            "88000-000",
            "Seguradora Exemplo - 22.333.444/0001-55",
            "APOL-1",
            "AVB001, AVB002",
        ],
    );
    assert!(texto.contains("Produto perigoso ONU 1203: GASOLINA, classe 3, grupo II"));
    for ausente in [
        "SEM VALOR FISCAL",
        "CONTINGÊNCIA",
        "HOMOLOGAÇÃO",
        "ENCERRADO",
    ] {
        assert!(!texto.contains(ausente), "{ausente}");
    }
    // Código de barras e QR Code são retângulos.
    assert!(paginas[0].desenho.matches(" re\n").count() > 300);
}

#[test]
fn outros_modais() {
    let paisagem = {
        let mut options = DamdfeOptions::default();
        options.orientation = Orientation::Landscape;
        options
    };
    let aereo = Manifesto::modal(
        2,
        "<aereo><nac>PT</nac><matr>ABCD</matr><nVoo>AB1234</nVoo><cAerEmb>POA</cAerEmb>\
         <cAerDes>FLN</cAerDes><dVoo>2026-06-05</dVoo></aereo>",
    );
    let texto = gerar("aereo", &aereo, &DamdfeOptions::default()).texto();
    confere(
        &texto,
        &[
            "Modal Aéreo de Carga",
            "PT",
            "ABCD",
            "AB1234",
            "05/06/2026",
            "POA",
            "FLN",
        ],
    );

    let aquaviario = Manifesto::modal(
        3,
        "<aquav><irin>IRIN123</irin><tpEmb>01</tpEmb><cEmbar>EMB01</cEmbar><xEmbar>Navio Rio Negro</xEmbar>\
         <nViag>77</nViag><cPrtEmb>BRPOA</cPrtEmb><cPrtDest>BRMAO</cPrtDest><tpNav>1</tpNav>\
         <infTermCarreg><cTermCarreg>T001</cTermCarreg><xTermCarreg>Terminal Sul</xTermCarreg></infTermCarreg>\
         <infTermDescarreg><cTermDescarreg>T002</cTermDescarreg><xTermDescarreg>Terminal Norte</xTermDescarreg></infTermDescarreg>\
         <infEmbComb><cEmbComb>C1</cEmbComb><xBalsa>Balsa Um</xBalsa></infEmbComb>\
         <infUnidCargaVazia><idUnidCargaVazia>VAZ1</idUnidCargaVazia><tpUnidCargaVazia>1</tpUnidCargaVazia></infUnidCargaVazia></aquav>",
    );
    let pdf = gerar("aquav", &aquaviario, &paisagem);
    assert!((pdf.paginas()[0].tamanho.0 - 297.0).abs() < 0.1);
    confere(
        &pdf.texto(),
        &[
            "Modal Aquaviário de Carga",
            "EMB01 - Navio Rio Negro",
            "Terminal Sul",
            "Terminal Norte",
            "BRPOA",
            "BRMAO",
            "Cabotagem",
            "Balsa Um",
            "VAZ1",
        ],
    );

    let vagao = |n: usize| {
        format!(
            "<vag><pesoBC>80.000</pesoBC><pesoR>90.500</pesoR><tpVag>GFD</tpVag><serie>X99</serie>\
             <nVag>{n:06}</nVag><nSeq>{n}</nSeq><TU>75.250</TU></vag>"
        )
    };
    let vagoes: String = (1..=150).map(vagao).collect();
    let ferroviario = Manifesto::modal(
        4,
        &format!(
            "<ferrov><trem><xPref>TREM9</xPref><dhTrem>2026-06-04T08:00:00-03:00</dhTrem><xOri>POA</xOri>\
             <xDest>FLN</xDest><qVag>150</qVag></trem>{vagoes}</ferrov>"
        ),
    );
    let pdf = gerar("ferrov", &ferroviario, &paisagem);
    let texto = pdf.texto();
    confere(
        &texto,
        &[
            "Modal Ferroviário de Carga",
            "TREM9",
            "04/06/2026 08:00:00",
            "75,250",
        ],
    );
    for n in 1..=150 {
        let vagao = format!("{n:06}");
        assert_eq!(texto.lines().filter(|l| **l == vagao).count(), 1);
    }
    let paginas = pdf.paginas();
    assert!(paginas.len() > 2);
    for (i, pagina) in paginas.iter().enumerate() {
        confere(
            &pagina.texto,
            &[&format!("{}/{}", i + 1, paginas.len()), "CHAVE DE ACESSO"],
        );
    }
}

#[test]
fn relacao_de_documentos_continua_nas_folhas() {
    let mut manifesto = Manifesto::rodoviario();
    let nota = |n| format!("<infNFe><chNFe>{n:044}</chNFe></infNFe>");
    let notas: String = (1..=300).map(nota).collect();
    manifesto.documentos = format!(
        "<infMunDescarga><cMunDescarga>4205407</cMunDescarga><xMunDescarga>Florianópolis</xMunDescarga>{notas}</infMunDescarga>"
    );
    let mut options = DamdfeOptions::default();
    let pdf = gerar("notas", &manifesto, &options);
    assert!(pdf.paginas().len() > 3);
    let texto = pdf.texto();
    assert_eq!(
        texto.lines().filter(|l| l.starts_with("NF-e  ")).count(),
        300
    );
    confere(&texto, &["AVB001, AVB002"]);

    options.documents = false;
    let pdf = gerar("sem-notas", &manifesto, &options);
    assert_eq!(pdf.paginas().len(), 1);
    assert!(!pdf.texto().contains("NF-e  "));
}

#[test]
fn tarjas_de_cada_situacao() {
    let mut manifesto = Manifesto::rodoviario();
    let mut options = DamdfeOptions::default();
    options.cancelled = true;
    options.closed = true;
    options.watermark = Some("SEGUNDA VIA".into());
    let texto = gerar("cancelado", &manifesto, &options).texto();
    confere(&texto, &["SEGUNDA VIA", "CANCELADO", "ENCERRADO"]);

    let padrao = DamdfeOptions::default();
    manifesto.ambiente = 2;
    let texto = gerar("homologacao", &manifesto, &padrao).texto();
    confere(&texto, &["HOMOLOGAÇÃO"]);
    let corrido = texto.replace('\n', " ");
    assert!(corrido.contains("EMITIDO EM AMBIENTE DE HOMOLOGAÇÃO – SEM VALOR FISCAL"));

    manifesto.ambiente = 1;
    manifesto.tp_emis = 2;
    manifesto.protocolo = false;
    let texto = gerar("contingencia", &manifesto, &padrao).texto();
    confere(&texto, &["CONTINGÊNCIA"]);
    let corrido = texto.replace('\n', " ");
    assert!(corrido.contains("EMISSÃO EM CONTINGÊNCIA. Obrigatória a autorização em 168 horas"));
    assert!(!texto.contains("SEM VALOR FISCAL"));

    manifesto.tp_emis = 1;
    let texto = gerar("sem-protocolo", &manifesto, &padrao).texto();
    confere(
        &texto,
        &["SEM VALOR FISCAL", "MDF-e SEM AUTORIZAÇÃO DE USO"],
    );
}

#[test]
fn recusa_outro_documento() {
    let erro = render_damdfe_xml("<NFe/>", &DamdfeOptions::default()).unwrap_err();
    assert!(matches!(erro, PdfError::InvalidXml(_)));
}
