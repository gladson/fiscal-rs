//! DANFSe em folha A4.

mod common;

use common::Pdf;
use fiscal_core::newtypes::Cents;
use fiscal_pdf::*;

const CHAVE: &str = "13026032212345678000199000000000004226127654321009";
const ASSINATURA: &str = "<Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\"><SignedInfo>\
    <CanonicalizationMethod Algorithm=\"http://www.w3.org/TR/2001/REC-xml-c14n-20010315\"/>\
    <SignatureMethod Algorithm=\"http://www.w3.org/2000/09/xmldsig#rsa-sha1\"/><Reference URI=\"#x\"><Transforms>\
    <Transform Algorithm=\"http://www.w3.org/2000/09/xmldsig#enveloped-signature\"/>\
    <Transform Algorithm=\"http://www.w3.org/TR/2001/REC-xml-c14n-20010315\"/></Transforms>\
    <DigestMethod Algorithm=\"http://www.w3.org/2000/09/xmldsig#sha1\"/><DigestValue>AAAAAAAAAAAAAAAAAAAAAAAAAAA=</DigestValue>\
    </Reference></SignedInfo><SignatureValue>AA==</SignatureValue><KeyInfo><X509Data><X509Certificate>AA==</X509Certificate>\
    </X509Data></KeyInfo></Signature>";

/// O que muda de uma nota nacional para outra.
struct Nacional {
    ambiente: u8,
    codigo: &'static str,
    descricao: String,
    /// Grupos entre `prest` e `serv`.
    pessoas: String,
    informacoes: String,
    trib_issqn: u8,
}

impl Nacional {
    fn nova() -> Self {
        Self {
            ambiente: 1,
            codigo: "010701",
            descricao: "Suporte técnico &amp; manutenção de sistemas".into(),
            pessoas: "<toma><CNPJ>98765432000198</CNPJ><IM>7788</IM><xNome>Comércio São João Ltda</xNome>\
                <end><endNac><cMun>3550308</cMun><CEP>01310100</CEP></endNac><xLgr>Avenida Paulista</xLgr>\
                <nro>1000</nro><xCpl>Sala 5</xCpl><xBairro>Bela Vista</xBairro></end><fone>1133334444</fone>\
                <email>fiscal@exemplo.com.br</email></toma><indDest>0</indDest>"
                .into(),
            informacoes: "<infoCompl><docRef>Contrato 12</docRef><xPed>PED-9</xPed><gItemPed><xItemPed>1</xItemPed>\
                <xItemPed>2</xItemPed></gItemPed><xInfComp>Referente a dezembro</xInfComp></infoCompl>"
                .into(),
            trib_issqn: 1,
        }
    }

    fn xml(&self) -> String {
        format!(
            "<NFSe xmlns=\"http://www.sped.fazenda.gov.br/nfse\" versao=\"1.02\"><infNFSe Id=\"NFS{CHAVE}\">\
             <xLocEmi>Manaus</xLocEmi><xLocPrestacao>Manaus</xLocPrestacao><nNFSe>42</nNFSe><cLocIncid>1302603</cLocIncid>\
             <xLocIncid>Manaus</xLocIncid><xTribNac>Suporte técnico em informática</xTribNac><verAplic>1.0</verAplic><ambGer>2</ambGer>\
             <tpEmis>1</tpEmis><cStat>100</cStat><dhProc>2026-12-20T10:00:05-04:00</dhProc><nDFSe>9001</nDFSe>\
             <emit><CNPJ>12345678000199</CNPJ><IM>4455</IM><xNome>Oficina de Software Ltda</xNome><enderNac><xLgr>Rua das Acácias</xLgr>\
             <nro>100</nro><xBairro>Adrianópolis</xBairro><cMun>1302603</cMun><UF>AM</UF><CEP>69057000</CEP></enderNac>\
             <fone>92999998888</fone><email>contato@exemplo.com.br</email></emit>\
             <valores><vBC>950.00</vBC><pAliqAplic>5.00</pAliqAplic><vISSQN>47.50</vISSQN><vTotalRet>15.00</vTotalRet><vLiq>935.00</vLiq></valores>\
             <IBSCBS><cLocalidadeIncid>1302603</cLocalidadeIncid><xLocalidadeIncid>Manaus</xLocalidadeIncid><valores><vBC>902.50</vBC>\
             <uf><pIBSUF>0.10</pIBSUF><pRedAliqUF>60.00</pRedAliqUF><pAliqEfetUF>0.04</pAliqEfetUF></uf>\
             <mun><pIBSMun>0.00</pIBSMun><pAliqEfetMun>0.00</pAliqEfetMun></mun>\
             <fed><pCBS>0.90</pCBS><pRedAliqCBS>60.00</pRedAliqCBS><pAliqEfetCBS>0.36</pAliqEfetCBS></fed></valores>\
             <totCIBS><vTotNF>938.61</vTotNF><gIBS><vIBSTot>0.36</vIBSTot><gIBSUFTot><vDifUF>0.00</vDifUF><vIBSUF>0.36</vIBSUF></gIBSUFTot>\
             <gIBSMunTot><vDifMun>0.00</vDifMun><vIBSMun>0.00</vIBSMun></gIBSMunTot></gIBS><gCBS><vDifCBS>0.00</vDifCBS><vCBS>3.25</vCBS></gCBS></totCIBS></IBSCBS>\
             <DPS versao=\"1.02\"><infDPS Id=\"DPS130260321234567800019900001000000000000007\"><tpAmb>{}</tpAmb><dhEmi>2026-12-20T09:59:00-04:00</dhEmi>\
             <verAplic>1.0</verAplic><serie>1</serie><nDPS>7</nDPS><dCompet>2026-12-19</dCompet><tpEmit>1</tpEmit><finNFSe>0</finNFSe><cLocEmi>1302603</cLocEmi>\
             <prest><CNPJ>12345678000199</CNPJ><regTrib><opSimpNac>1</opSimpNac><regEspTrib>0</regEspTrib></regTrib></prest>{}\
             <serv><locPrest><cLocPrestacao>1302603</cLocPrestacao></locPrest><cServ><cTribNac>{}</cTribNac><cNBS>115022000</cNBS>\
             <xDescServ>{}</xDescServ></cServ>{}</serv>\
             <valores><vServPrest><vServ>1000.00</vServ></vServPrest><vDescCondIncond><vDescIncond>50.00</vDescIncond></vDescCondIncond>\
             <trib><tribMun><tribISSQN>{}</tribISSQN><tpRetISSQN>1</tpRetISSQN></tribMun><tribFed><piscofins><CST>01</CST><vBCPisCofins>950.00</vBCPisCofins>\
             <pAliqPis>0.65</pAliqPis><pAliqCofins>3.00</pAliqCofins><vPis>6.18</vPis><vCofins>28.50</vCofins><tpRetPisCofins>0</tpRetPisCofins></piscofins>\
             <vRetIRRF>15.00</vRetIRRF></tribFed><totTrib><vTotTrib><vTotTribFed>134.50</vTotTribFed><vTotTribEst>0.00</vTotTribEst>\
             <vTotTribMun>47.50</vTotTribMun></vTotTrib></totTrib></trib></valores>\
             <IBSCBS><indFinal>0</indFinal><cIndOp>100301</cIndOp><valores><trib><CST>200</CST><cClassTrib>200034</cClassTrib></trib></valores></IBSCBS>\
             </infDPS>{ASSINATURA}</DPS></infNFSe>{ASSINATURA}</NFSe>",
            self.ambiente,
            self.pessoas,
            self.codigo,
            self.descricao,
            self.informacoes,
            self.trib_issqn,
        )
    }
}

fn gerar(nome: &str, xml: &str, options: &DanfseOptions) -> Pdf {
    let pdf = Pdf::ler(render_danfse_xml(xml, options).unwrap());
    if let Ok(dir) = std::env::var("PDF_DIR") {
        std::fs::write(format!("{dir}/danfse-{nome}.pdf"), &pdf.bytes).unwrap();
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
fn exemplo_nacional_segue_o_xsd() {
    let nota = Nacional::nova().xml();
    fiscal_xsd::schemas::nfse_102::nfse()
        .validate(&nota)
        .unwrap();
}

#[test]
fn modelo_da_nt_008() {
    let pdf = gerar(
        "nacional",
        &Nacional::nova().xml(),
        &DanfseOptions::default(),
    );
    let paginas = pdf.paginas();
    assert_eq!(paginas.len(), 1);
    assert!((paginas[0].tamanho.0 - 210.0).abs() < 0.1);
    let texto = &paginas[0].texto;
    confere(
        texto,
        &[
            "DANFSe v2.0",
            "Documento Auxiliar da NFS-e",
            "Município: Manaus / AM",
            "Ambiente Gerador: Sistema Nacional da NFS-e",
            "Tipo de Ambiente: Produção",
            CHAVE,
            "42",
            "19/12/2026",
            "20/12/2026 10:00:05",
            "20/12/2026 09:59:00",
            "Prestador",
            "NFS-e Gerada",
            "NFS-e regular",
            // Os dados do prestador saem do emitente quando a DPS os omite.
            "Oficina de Software Ltda",
            "12.345.678/0001-99",
            "4455",
            "(92) 99999-8888",
            "Manaus / AM",
            "1302603 / 69057-000",
            "Rua das Acácias, 100, Adrianópolis",
            "Não Optante",
            "Comércio São João Ltda",
            "São Paulo / SP",
            "3550308 / 01310-100",
            "O DESTINATÁRIO É O PRÓPRIO TOMADOR/ADQUIRENTE DA OPERAÇÃO",
            "INTERMEDIÁRIO DA OPERAÇÃO NÃO IDENTIFICADO NA NFS-e",
            "01.07.01",
            "115022000",
            "Manaus / AM / BR",
            "Suporte técnico em informática",
            "Suporte técnico & manutenção de sistemas",
            "Operação tributável",
            "Nenhum",
            "R$ 950,00",
            "5,00%",
            "Não Retido",
            "R$ 47,50",
            "R$ 15,00",
            "R$ 6,18",
            "PIS/COFINS/CSLL Não Retidos",
            "200 / 200034",
            "100301 / 1302603 / Manaus / AM",
            // Desconto, ISSQN, PIS e COFINS.
            "R$ 132,18",
            "R$ 902,50",
            "60,00% / - / 60,00%",
            "0,10% / 0,00%",
            "0,04%",
            "R$ 0,36",
            "0,36%",
            "R$ 3,25",
            "R$ 1.000,00",
            "R$ 50,00",
            "R$ 935,00",
            "R$ 3,61",
            "R$ 938,61",
            "Inf. Cont.: Referente a dezembro | Doc. Ref.: Contrato 12 | Núm. Ped.: PED-9 | Item Ped.: 1, 2",
            "Totais Aproximados dos Tributos cfe. Lei nº 12.741/2012: Federais: R$ 134,50; Estaduais: R$ 0,00; Municipais: R$ 47,50",
        ],
    );
    for ausente in [
        "SEM VALIDADE",
        "CANCELADA",
        "SUBSTITUÍDA",
        "DATA CIENTIFICAÇÃO",
    ] {
        assert!(!texto.contains(ausente), "{ausente}");
    }
    assert!(paginas[0].desenho.matches(" re\n").count() > 200);
}

/// A versão 1.01 põe a classificação do IBS e da CBS dentro de `gIBSCBS`.
#[test]
fn classificacao_na_versao_1_01() {
    let class = "<CST>200</CST><cClassTrib>200034</cClassTrib>";
    let xml = Nacional::nova().xml();
    let antiga = xml.replace(class, &format!("<gIBSCBS>{class}</gIBSCBS>"));
    assert_ne!(xml, antiga);
    for xml in [xml, antiga] {
        let doc = DanfseDoc::from_xml(&xml).unwrap();
        let ibs_cbs = doc.ibs_cbs.unwrap();
        assert_eq!(ibs_cbs.cst, "200");
        assert_eq!(ibs_cbs.c_class_trib, "200034");
    }
}

#[test]
fn quadros_suprimidos_e_situacoes() {
    let mut nota = Nacional::nova();
    nota.ambiente = 2;
    nota.codigo = "990101";
    nota.pessoas = "<indDest>1</indDest>".into();
    let mut options = DanfseOptions::default();
    options.cancelled = true;
    options.replaced = true;
    options.receipt_stub = true;
    let texto = gerar("suprimida", &nota.xml(), &options).texto();
    confere(
        &texto,
        &[
            "NFS-e SEM VALIDADE JURÍDICA",
            "Tipo de Ambiente: Homologação",
            "CANCELADA",
            "SUBSTITUÍDA",
            "TOMADOR/ADQUIRENTE DA OPERAÇÃO NÃO IDENTIFICADO NA NFS-e",
            "DESTINATÁRIO DA OPERAÇÃO NÃO IDENTIFICADO NA NFS-e",
            "TRIBUTAÇÃO MUNICIPAL (ISSQN) - OPERAÇÃO NÃO SUJEITA AO ISSQN",
            "DATA CIENTIFICAÇÃO",
            &format!("42 / {CHAVE}"),
        ],
    );
    // Item 99 da lista: o município não aparece no cabeçalho.
    assert!(!texto.contains("Município: "));
}

/// O caso de maior ocupação: todos os quadros e os textos no limite. A NT exige uma página.
#[test]
fn textos_no_limite_cabem_em_uma_pagina() {
    let pessoa = "<CNPJ>98765432000198</CNPJ><xNome>Pessoa</xNome><end><endNac><cMun>3550308</cMun><CEP>01310100</CEP></endNac>\
        <xLgr>Rua</xLgr><nro>1</nro><xBairro>Centro</xBairro></end>";
    let mut nota = Nacional::nova();
    nota.pessoas = format!(
        "<toma>{pessoa}</toma><indDest>1</indDest><dest>{pessoa}</dest><interm>{pessoa}</interm>"
    );
    nota.descricao = "Serviço prestado ".repeat(120).trim_end().into();
    let texto_longo = "Observação importante ".repeat(100);
    nota.informacoes = format!(
        "<infoCompl><xInfComp>{}</xInfComp></infoCompl>",
        texto_longo.trim_end()
    );
    let xml = nota.xml();
    let mut options = DanfseOptions::default();
    for canhoto in [false, true] {
        options.receipt_stub = canhoto;
        let pdf = gerar(&format!("cheia-{canhoto}"), &xml, &options);
        let paginas = pdf.paginas();
        assert_eq!(paginas.len(), 1);
        let texto = &paginas[0].texto;
        assert!(texto.contains("..."));
        assert!(texto.contains("Totais Aproximados dos Tributos cfe."));
        // Nada sai da área útil, nem invade o canhoto.
        let fim = if canhoto { 9.0 } else { 3.0 };
        let alturas = paginas[0].desenho.lines().filter(|l| l.ends_with(" Tm"));
        let menor = alturas
            .map(|l| l.split(' ').nth(5).unwrap().parse::<f32>().unwrap() * 25.4 / 72.0)
            .filter(|y| !canhoto || *y > 9.0)
            .fold(f32::MAX, f32::min);
        assert!(menor > fim, "{menor}");
    }
}

fn abrasf(discriminacao: &str, aliquota: &str) -> String {
    format!(
        "<n:CompNfse xmlns:n=\"http://www.abrasf.org.br/nfse.xsd\"><Nfse versao=\"2.03\"><InfNfse Id=\"n1\"><Numero>202600000000123</Numero>\
         <CodigoVerificacao>AB12-CD34</CodigoVerificacao><DataEmissao>2026-10-05T10:30:00</DataEmissao><OutrasInformacoes>Consulte no portal</OutrasInformacoes>\
         <ValoresNfse><BaseCalculo>1000.00</BaseCalculo><Aliquota>{aliquota}</Aliquota><ValorIss>50.00</ValorIss><ValorLiquidoNfse>935.00</ValorLiquidoNfse></ValoresNfse>\
         <PrestadorServico><IdentificacaoPrestador><CpfCnpj><Cnpj>12345678000199</Cnpj></CpfCnpj><InscricaoMunicipal>4455</InscricaoMunicipal></IdentificacaoPrestador>\
         <RazaoSocial>Oficina de Software Ltda</RazaoSocial><Endereco><Endereco>Rua A</Endereco><Numero>1</Numero><Bairro>Centro</Bairro>\
         <CodigoMunicipio>3552205</CodigoMunicipio><Uf>SP</Uf><Cep>18035000</Cep></Endereco><Contato><Telefone>1533334444</Telefone></Contato></PrestadorServico>\
         <OrgaoGerador><CodigoMunicipio>3552205</CodigoMunicipio><Uf>SP</Uf></OrgaoGerador>\
         <DeclaracaoPrestacaoServico><InfDeclaracaoPrestacaoServico><Rps><IdentificacaoRps><Numero>77</Numero><Serie>A</Serie><Tipo>1</Tipo></IdentificacaoRps>\
         <DataEmissao>2026-10-04</DataEmissao><Status>1</Status></Rps><Competencia>2026-10-01</Competencia>\
         <Servico><Valores><ValorServicos>1000.00</ValorServicos><ValorPis>6.50</ValorPis><ValorCofins>30.00</ValorCofins><ValorIr>15.00</ValorIr></Valores>\
         <IssRetido>1</IssRetido><ResponsavelRetencao>1</ResponsavelRetencao><ItemListaServico>01.07</ItemListaServico><CodigoCnae>6209100</CodigoCnae>\
         <CodigoTributacaoMunicipio>620</CodigoTributacaoMunicipio><Discriminacao>{discriminacao}</Discriminacao><CodigoMunicipio>3552205</CodigoMunicipio>\
         <ExigibilidadeISS>1</ExigibilidadeISS><MunicipioIncidencia>3552205</MunicipioIncidencia></Servico>\
         <Prestador><CpfCnpj><Cnpj>12345678000199</Cnpj></CpfCnpj></Prestador>\
         <Tomador><IdentificacaoTomador><CpfCnpj><Cpf>12345678909</Cpf></CpfCnpj></IdentificacaoTomador><RazaoSocial>Maria da Conceição</RazaoSocial></Tomador>\
         <OptanteSimplesNacional>2</OptanteSimplesNacional><IncentivoFiscal>2</IncentivoFiscal></InfDeclaracaoPrestacaoServico></DeclaracaoPrestacaoServico>\
         </InfNfse></Nfse></n:CompNfse>"
    )
}

#[test]
fn abrasf_dentro_da_resposta() {
    let nota = abrasf("Manutenção de sistemas\nParcela 1 de 2", "0.05");
    fiscal_xsd::schemas::abrasf_203().validate(&nota).unwrap();
    let resposta = format!("<GerarNfseResposta><ListaNfse>{nota}</ListaNfse></GerarNfseResposta>");
    let mut options = DanfseOptions::default();
    options.consult_url = Some("https://nfse.exemplo.sp.gov.br/AB12-CD34".into());
    let pdf = gerar("abrasf", &resposta, &options);
    let texto = pdf.texto();
    confere(
        &texto,
        &[
            "Nota Fiscal de Serviço Eletrônica",
            "Município: Sorocaba / SP",
            "AB12-CD34",
            "202600000000123",
            "01/10/2026",
            "05/10/2026 10:30:00",
            "77",
            "04/10/2026",
            "Oficina de Software Ltda",
            "123.456.789-09",
            "Maria da Conceição",
            "01.07 / 620",
            "Manutenção de sistemas",
            "Parcela 1 de 2",
            "Exigível",
            // 0.05 conferido com a base e o imposto.
            "5,00%",
            "Retido pelo Tomador",
            // PIS, COFINS, IR e ISS.
            "R$ 101,50",
            "R$ 935,00",
            "Outras informações: Consulte no portal",
        ],
    );
    // Quadros que só existem no padrão nacional.
    for ausente in ["DANFSe v2.0", "DESTINATÁRIO", "TRIBUTAÇÃO IBS / CBS"] {
        assert!(!texto.contains(ausente), "{ausente}");
    }
    assert!(pdf.paginas()[0].desenho.matches(" re\n").count() > 150);

    let cancelada = resposta.replace("</Nfse>", "</Nfse><NfseCancelamento/>");
    confere(
        &gerar("abrasf-cancelada", &cancelada, &options).texto(),
        &["CANCELADA"],
    );
}

#[test]
fn discriminacao_municipal_longa_continua_em_outra_folha() {
    let linhas: Vec<String> = (1..=150).map(|n| format!("Linha {n:03}")).collect();
    let xml = abrasf(&linhas.join("\n"), "5.00");
    let pdf = gerar("abrasf-longa", &xml, &DanfseOptions::default());
    assert!(pdf.paginas().len() > 1);
    let texto = pdf.texto();
    let impressas: Vec<&str> = texto.lines().filter(|l| l.starts_with("Linha ")).collect();
    assert_eq!(impressas, linhas);
    confere(
        &texto,
        &[
            "Continua na próxima folha",
            "DESCRIÇÃO DO SERVIÇO (CONTINUAÇÃO)",
        ],
    );
}

#[test]
fn prefeitura_de_sao_paulo() {
    let xml = "<RetornoConsulta xmlns=\"http://www.prefeitura.sp.gov.br/nfe\"><Cabecalho xmlns=\"\"><Sucesso>true</Sucesso></Cabecalho>\
        <NFe xmlns=\"\"><ChaveNFe><InscricaoPrestador>31000000</InscricaoPrestador><NumeroNFe>456</NumeroNFe><CodigoVerificacao>ABCD1234</CodigoVerificacao></ChaveNFe>\
        <DataEmissaoNFe>2026-10-05T10:30:00</DataEmissaoNFe><ChaveRPS><InscricaoPrestador>31000000</InscricaoPrestador><SerieRPS>A</SerieRPS><NumeroRPS>9</NumeroRPS></ChaveRPS>\
        <DataEmissaoRPS>2026-10-04</DataEmissaoRPS><DataFatoGeradorNFe>2026-10-04T00:00:00</DataFatoGeradorNFe>\
        <CPFCNPJPrestador><CNPJ>12345678000199</CNPJ></CPFCNPJPrestador><RazaoSocialPrestador>Oficina de Software Ltda</RazaoSocialPrestador>\
        <EnderecoPrestador><TipoLogradouro>R</TipoLogradouro><Logradouro>Augusta</Logradouro><NumeroEndereco>10</NumeroEndereco><Bairro>Centro</Bairro>\
        <Cidade>3550308</Cidade><UF>SP</UF><CEP>1305000</CEP></EnderecoPrestador><StatusNFe>C</StatusNFe><TributacaoNFe>T</TributacaoNFe><OpcaoSimples>4</OpcaoSimples>\
        <ValorServicos>1000</ValorServicos><ValorDeducoes>100</ValorDeducoes><ValorPIS>6.5</ValorPIS><CodigoServico>2660</CodigoServico>\
        <AliquotaServicos>0.029</AliquotaServicos><ValorISS>26.10</ValorISS><ValorCredito>0</ValorCredito><ISSRetido>true</ISSRetido>\
        <CPFCNPJTomador><CPF>12345678909</CPF></CPFCNPJTomador><RazaoSocialTomador>Maria da Conceição</RazaoSocialTomador>\
        <Discriminacao>Suporte técnico|Outubro de 2026</Discriminacao><ValorCargaTributaria>134.5</ValorCargaTributaria>\
        <IBSCBS><finNFSe>0</finNFSe><indFinal>0</indFinal><cIndOp>100301</cIndOp><valores><trib><gIBSCBS><cClassTrib>000001</cClassTrib></gIBSCBS></trib></valores></IBSCBS>\
        <RetornoComplementarIBSCBS><ValorBCIBSCBS>867.40</ValorBCIBSCBS><ValorAliqEstadualIBS>0.10</ValorAliqEstadualIBS><ValorEstadualIBS>0.87</ValorEstadualIBS>\
        <ValorIBS>0.87</ValorIBS><ValorAliqCBS>0.90</ValorAliqCBS><ValorCBS>7.81</ValorCBS></RetornoComplementarIBSCBS></NFe></RetornoConsulta>";
    let texto = gerar("saopaulo", xml, &DanfseOptions::default()).texto();
    confere(
        &texto,
        &[
            "Município: São Paulo / SP",
            "ABCD1234",
            "456",
            "04/10/2026",
            "CANCELADA",
            "R Augusta, 10, Centro",
            "3550308 / 01305-000",
            "Optante pelo Simples Nacional - DAS",
            "2660",
            "Suporte técnico",
            "Outubro de 2026",
            "Tributado em São Paulo",
            "R$ 900,00",
            "2,90%",
            "R$ 26,10",
            "Retido pelo Tomador",
            "000 / 000001",
            "R$ 867,40",
            "R$ 7,81",
            "R$ 8,68",
            "Total aproximado dos tributos (Lei nº 12.741/2012): R$ 134,50",
        ],
    );
    let doc = DanfseDoc::from_xml(xml).unwrap();
    assert_eq!(
        doc.consult_url.as_deref(),
        Some(
            "https://nfe.prefeitura.sp.gov.br/contribuinte/notaprint.aspx?inscricao=31000000&nf=456&verificacao=ABCD1234"
        )
    );
    // O XML não traz o valor líquido, e o crate não o inventa.
    assert_eq!(doc.totals.net, None);
}

/// ABRASF 1.00: os dados do RPS ficam no próprio `InfNfse`.
#[test]
fn abrasf_antiga() {
    let xml = "<Nfse><InfNfse><Numero>9</Numero><CodigoVerificacao>XYZ</CodigoVerificacao><DataEmissao>2026-10-05T10:30:00</DataEmissao>\
        <IdentificacaoRps><Numero>5</Numero><Serie>1</Serie></IdentificacaoRps><NaturezaOperacao>1</NaturezaOperacao><OptanteSimplesNacional>1</OptanteSimplesNacional>\
        <Competencia>2026-10-05T00:00:00</Competencia><Servico><Valores><ValorServicos>100.00</ValorServicos><IssRetido>2</IssRetido><ValorIss>2.00</ValorIss>\
        <BaseCalculo>100.00</BaseCalculo><Aliquota>2.0000</Aliquota><ValorLiquidoNfse>100.00</ValorLiquidoNfse></Valores><ItemListaServico>1.07</ItemListaServico>\
        <Discriminacao>Suporte</Discriminacao><CodigoMunicipio>3552205</CodigoMunicipio></Servico>\
        <PrestadorServico><IdentificacaoPrestador><Cnpj>12345678000199</Cnpj></IdentificacaoPrestador><RazaoSocial>Oficina Ltda</RazaoSocial></PrestadorServico>\
        <TomadorServico><IdentificacaoTomador><CpfCnpj><Cnpj>98765432000198</Cnpj></CpfCnpj></IdentificacaoTomador><RazaoSocial>Comércio Ltda</RazaoSocial></TomadorServico></InfNfse></Nfse>";
    let doc = DanfseDoc::from_xml(xml).unwrap();
    assert_eq!(doc.dps_number, "5");
    assert_eq!(doc.simples, "Optante");
    assert_eq!(doc.provider.tax_id, "12345678000199");
    assert_eq!(doc.customer.unwrap().name, "Comércio Ltda");
    assert_eq!(doc.totals.net, Some(Cents(10_000)));
    assert_eq!(doc.totals.withholdings, None);
    let issqn = doc.issqn.unwrap();
    assert_eq!(issqn.kind, "Tributação no município");
    assert_eq!(issqn.withholding, "Não Retido");
    assert_eq!(issqn.rate.as_deref(), Some("2.0000"));
}

#[test]
fn recusa_documento_sem_uma_unica_nota() {
    let duas = format!("<Lista>{0}{0}</Lista>", abrasf("A", "5.00"));
    for xml in ["", "<NFe><infNFe/></NFe>", "<NFSe/>", &duas] {
        let erro = render_danfse_xml(xml, &DanfseOptions::default()).unwrap_err();
        assert!(matches!(erro, PdfError::InvalidXml(_)), "{erro}");
    }
}

#[test]
fn visualiza_antes_de_emitir() {
    let mut doc = DanfseDoc::default();
    doc.provider.name = "Oficina Ltda".into();
    doc.service.description = "Consultoria".into();
    doc.totals.service = Some(Cents(1_500));
    let pdf = Pdf::ler(render_danfse(&doc, &DanfseOptions::default()).unwrap());
    confere(&pdf.texto(), &["Oficina Ltda", "Consultoria", "R$ 15,00"]);
}

/// Os grupos do padrão nacional dentro do ABRASF, na forma em que os provedores os publicam.
#[test]
fn ibs_cbs_na_abrasf() {
    let classe = "<CST>200</CST><cClassTrib>200034</cClassTrib>";
    let taxas = |uf: [&str; 3], cbs: [&str; 3]| {
        let [p, red, efetiva] = uf;
        let [p_cbs, red_cbs, efetiva_cbs] = cbs;
        format!(
            "<uf><pIBSUF>{p}</pIBSUF><pRedAliqUF>{red}</pRedAliqUF><pAliqEfetUF>{efetiva}</pAliqEfetUF></uf>\
             <mun><pIBSMun>0.00</pIBSMun><pAliqEfetMun>0.00</pAliqEfetMun></mun>\
             <fed><pCBS>{p_cbs}</pCBS><pRedAliqCBS>{red_cbs}</pRedAliqCBS><pAliqEfetCBS>{efetiva_cbs}</pAliqEfetCBS></fed>"
        )
    };
    let nota = abrasf("Suporte", "5.00");
    // Como no padrão nacional: a classificação na declaração e o cálculo em InfNfse.
    let nacional = nota
        .replace(
            "</InfDeclaracaoPrestacaoServico>",
            &format!(
                "<IBSCBS><finNFSe>0</finNFSe><indFinal>0</indFinal><cIndOp>100301</cIndOp><indDest>0</indDest>\
                 <valores><trib><gIBSCBS>{classe}</gIBSCBS></trib></valores></IBSCBS></InfDeclaracaoPrestacaoServico>"
            ),
        )
        .replace(
            "</InfNfse>",
            &format!(
                "<IBSCBS><cLocalidadeIncid>3552205</cLocalidadeIncid><xLocalidadeIncid>Sorocaba</xLocalidadeIncid>\
                 <pRedutor>0.00</pRedutor><valores><vBC>913.50</vBC>{}</valores><totCIBS><vTotNF>938.66</vTotNF>\
                 <gIBS><vIBSTot>0.37</vIBSTot><gIBSUFTot><vDifUF>0.00</vDifUF><vIBSUF>0.37</vIBSUF></gIBSUFTot>\
                 <gIBSMunTot><vDifMun>0.00</vDifMun><vIBSMun>0.00</vIBSMun></gIBSMunTot></gIBS>\
                 <gCBS><vDifCBS>0.00</vDifCBS><vCBS>3.29</vCBS></gCBS></totCIBS></IBSCBS></InfNfse>",
                taxas(["0.10", "60.00", "0.04"], ["0.90", "60.00", "0.36"])
            ),
        );
    // A classificação e a base no serviço, o cálculo em IBSCBSTotal e as alíquotas em fração.
    let no_servico = nota
        .replace(
            "</Valores><IssRetido>",
            &format!(
                "<IBSCBS><cIndOp>100301</cIndOp><gIBSCBS>{classe}<cLocalidadeIncid>3552205</cLocalidadeIncid>\
                 <vBC>913.50</vBC></gIBSCBS></IBSCBS></Valores><IssRetido>"
            ),
        )
        .replace("<ValorPis>6.50</ValorPis><ValorCofins>30.00</ValorCofins>", "")
        .replace(
            "<ValorIr>",
            "<tribFed><piscofins><vPis>6.50</vPis><vCofins>30.00</vCofins></piscofins></tribFed><ValorIr>",
        )
        .replace(
            "</InfNfse>",
            &format!(
                "<IBSCBSTotal><xLocalidadeIncid>Sorocaba</xLocalidadeIncid><valores>{}</valores>\
                 <totCIBS><vTotNF>938.66</vTotNF></totCIBS><gIBS><vIBSTot>0.37</vIBSTot></gIBS>\
                 <gIBSUFTot><vIBSUF>0.37</vIBSUF></gIBSUFTot><gIBSMunTot><vIBSMun>0.00</vIBSMun></gIBSMunTot>\
                 <gCBS><vCBS>3.29</vCBS></gCBS></IBSCBSTotal></InfNfse>",
                taxas(["0.0010", "0.6000", "0.0004"], ["0.0090", "0.6000", "0.0036"])
            ),
        );
    for (nome, xml) in [
        ("abrasf-ibscbs", nacional),
        ("abrasf-ibscbs-servico", no_servico),
    ] {
        let texto = gerar(nome, &xml, &DanfseOptions::default()).texto();
        confere(
            &texto,
            &[
                "TRIBUTAÇÃO IBS / CBS",
                "200 / 200034",
                "100301 / 3552205 / Sorocaba / SP",
                // ISS, PIS e COFINS.
                "R$ 86,50",
                "R$ 913,50",
                "60,00% / - / 60,00%",
                "0,10% / 0,00%",
                "0,04%",
                "0,90%",
                "0,36%",
                "R$ 0,37",
                "R$ 3,29",
                "R$ 3,66",
                "VALOR LÍQUIDO DA NFS-e + IBS/CBS",
                "R$ 938,66",
            ],
        );
    }
    // Sem os grupos, o quadro não sai.
    let texto = gerar("abrasf-sem", &nota, &DanfseOptions::default()).texto();
    assert!(!texto.contains("IBS"));
}

/// Há prefeitura que só devolve a classificação informada na declaração.
#[test]
fn ibs_cbs_na_abrasf_so_com_a_classificacao() {
    let xml = abrasf("Suporte", "5.00").replace(
        "</InfDeclaracaoPrestacaoServico>",
        "<IBSCBS><cClassTrib>000001</cClassTrib><cCindop>100301</cCindop></IBSCBS></InfDeclaracaoPrestacaoServico>",
    );
    let ibs_cbs = DanfseDoc::from_xml(&xml).unwrap().ibs_cbs.unwrap();
    assert_eq!(ibs_cbs.cst, "000");
    assert_eq!(ibs_cbs.c_class_trib, "000001");
    assert_eq!(ibs_cbs.operation, "100301");
    assert_eq!(
        (ibs_cbs.base, ibs_cbs.exclusions, ibs_cbs.ibs_total),
        (None, None, None)
    );
}
