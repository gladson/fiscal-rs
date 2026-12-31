//! Notas de exemplo e um leitor de PDF que serve só para os arquivos deste crate.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Read;

pub const CHAVE_NFE: &str = "13270312345678000199550010000001231000001234";
pub const CHAVE_NFCE: &str = "13270312345678000199650010000001231000001230";

/// Item com ICMS, IPI, PIS e COFINS. `reforma` vai logo antes de `</imposto>`.
pub fn item(numero: usize, descricao: &str, reforma: &str) -> String {
    format!(
        "<det nItem=\"{numero}\"><prod><cProd>P{numero:03}</cProd><cEAN>SEM GTIN</cEAN>\
         <xProd>{descricao}</xProd><NCM>84713012</NCM><CFOP>5102</CFOP><uCom>UN</uCom>\
         <qCom>2.0000</qCom><vUnCom>500.0000000000</vUnCom><vProd>1000.00</vProd>\
         <cEANTrib>SEM GTIN</cEANTrib><uTrib>UN</uTrib><qTrib>2.0000</qTrib>\
         <vUnTrib>500.0000000000</vUnTrib><indTot>1</indTot></prod><imposto>\
         <ICMS><ICMS00><orig>0</orig><CST>00</CST><modBC>3</modBC><vBC>1000.00</vBC>\
         <pICMS>18.0000</pICMS><vICMS>180.00</vICMS></ICMS00></ICMS>\
         <IPI><cEnq>999</cEnq><IPITrib><CST>50</CST><vBC>1000.00</vBC><pIPI>5.0000</pIPI>\
         <vIPI>50.00</vIPI></IPITrib></IPI>\
         <PIS><PISNT><CST>07</CST></PISNT></PIS><COFINS><COFINSNT><CST>07</CST></COFINSNT></COFINS>\
         {reforma}</imposto></det>"
    )
}

/// IBS e CBS sobre R$ 1.000,00, com redução de 60% na CBS.
pub const IBS_CBS: &str = "<IBSCBS><CST>200</CST><cClassTrib>200034</cClassTrib><gIBSCBS>\
    <vBC>1000.00</vBC><gIBSUF><pIBSUF>0.0500</pIBSUF><vIBSUF>0.50</vIBSUF></gIBSUF>\
    <gIBSMun><pIBSMun>0.0500</pIBSMun><vIBSMun>0.50</vIBSMun></gIBSMun><vIBS>1.00</vIBS>\
    <gCBS><pCBS>10.4000</pCBS><gRed><pRedAliq>60.0000</pRedAliq><pAliqEfet>4.1600</pAliqEfet>\
    </gRed><vCBS>41.60</vCBS></gCBS></gIBSCBS></IBSCBS>";

/// O que muda de uma nota de exemplo para outra.
pub struct Nota {
    pub modelo: u8,
    pub ambiente: u8,
    pub tp_emis: u8,
    pub tp_imp: u8,
    pub emissao: &'static str,
    pub itens: Vec<String>,
    /// Vai depois de `</ICMSTot>`.
    pub totais: String,
    pub inf_cpl: String,
    pub cobranca: String,
    pub protocolo: bool,
    /// Filhos do `nfeProc` depois do protocolo.
    pub eventos: String,
}

impl Nota {
    pub fn nfe() -> Self {
        Self {
            modelo: 55,
            ambiente: 1,
            tp_emis: 1,
            tp_imp: 1,
            emissao: "2026-10-05T10:30:00-04:00",
            itens: vec![item(1, "Notebook 14 polegadas", "")],
            totais: String::new(),
            inf_cpl: "Pedido 4567. Entrega em horário comercial.".into(),
            cobranca: "<cobr><fat><nFat>123</nFat><vOrig>1050.00</vOrig><vLiq>1050.00</vLiq></fat>\
                <dup><nDup>001</nDup><dVenc>2026-11-05</dVenc><vDup>525.00</vDup></dup>\
                <dup><nDup>002</nDup><dVenc>2026-12-05</dVenc><vDup>525.00</vDup></dup></cobr>"
                .into(),
            protocolo: true,
            eventos: String::new(),
        }
    }

    /// NF-e de 2027, com IBS e CBS cobrados no `vNFTot`.
    pub fn rtc() -> Self {
        let mut nota = Self::nfe();
        nota.emissao = "2027-03-01T10:30:00-04:00";
        nota.itens = vec![item(1, "Notebook 14 polegadas", IBS_CBS)];
        nota.totais = "<IBSCBSTot><vBCIBSCBS>1000.00</vBCIBSCBS><gIBS><gIBSUF><vDif>0.00</vDif>\
            <vDevTrib>0.00</vDevTrib><vIBSUF>0.50</vIBSUF></gIBSUF><gIBSMun><vDif>0.00</vDif>\
            <vDevTrib>0.00</vDevTrib><vIBSMun>0.50</vIBSMun></gIBSMun><vIBS>1.00</vIBS>\
            <vCredPres>0.00</vCredPres><vCredPresCondSus>0.00</vCredPresCondSus></gIBS><gCBS>\
            <vDif>0.00</vDif><vDevTrib>0.00</vDevTrib><vCBS>41.60</vCBS><vCredPres>0.00</vCredPres>\
            <vCredPresCondSus>0.00</vCredPresCondSus></gCBS></IBSCBSTot><vNFTot>1092.60</vNFTot>"
            .into();
        nota
    }

    pub fn nfce() -> Self {
        Self {
            modelo: 65,
            tp_imp: 4,
            cobranca: String::new(),
            ..Self::nfe()
        }
    }

    pub fn chave(&self) -> &'static str {
        if self.modelo == 65 {
            CHAVE_NFCE
        } else {
            CHAVE_NFE
        }
    }

    pub fn xml(&self) -> String {
        let chave = self.chave();
        let n = self.itens.len();
        let (produtos, icms, ipi) = (1000 * n, 180 * n, 50 * n);
        let nota = produtos + ipi;
        let contingencia = match self.tp_emis {
            1 => "",
            _ => {
                "<dhCont>2026-10-05T09:00:00-04:00</dhCont><xJust>Falha na internet do emitente</xJust>"
            }
        };
        let suplemento = match self.modelo {
            65 => format!(
                "<infNFeSupl><qrCode>https://sistemas.sefaz.am.gov.br/nfceweb/consultarNFCe.jsp?p={chave}|2|1|1|ABCDEF0123456789ABCDEF0123456789ABCDEF01</qrCode>\
                 <urlChave>www.sefaz.am.gov.br/nfce/consulta</urlChave></infNFeSupl>"
            ),
            _ => String::new(),
        };
        let destino = match self.modelo {
            65 => {
                "<dest><CPF>12345678909</CPF><xNome>Maria da Conceição</xNome><indIEDest>9</indIEDest></dest>"
            }
            _ => {
                "<dest><CNPJ>98765432000198</CNPJ><xNome>Comércio de Informática São João Ltda</xNome>\
                <enderDest><xLgr>Avenida Getúlio Vargas</xLgr><nro>200</nro><xCpl>Sala 5</xCpl><xBairro>Centro</xBairro>\
                <cMun>1302603</cMun><xMun>Manaus</xMun><UF>AM</UF><CEP>69020010</CEP><cPais>1058</cPais>\
                <xPais>BRASIL</xPais><fone>9233334444</fone></enderDest><indIEDest>1</indIEDest><IE>987654321</IE></dest>"
            }
        };
        let transporte = match self.modelo {
            65 => "<transp><modFrete>9</modFrete></transp>",
            _ => {
                "<transp><modFrete>0</modFrete><transporta><CNPJ>11222333000181</CNPJ><xNome>Transportes Rio Negro</xNome>\
                <IE>112233</IE><xEnder>Rodovia AM-010, km 12</xEnder><xMun>Manaus</xMun><UF>AM</UF></transporta>\
                <veicTransp><placa>ABC1D23</placa><UF>AM</UF><RNTC>12345678</RNTC></veicTransp>\
                <vol><qVol>3</qVol><esp>Caixa</esp><marca>ACME</marca><pesoL>10.500</pesoL><pesoB>12.000</pesoB></vol></transp>"
            }
        };
        let mut xml = String::new();
        write!(
            xml,
            "<NFe xmlns=\"http://www.portalfiscal.inf.br/nfe\"><infNFe versao=\"4.00\" Id=\"NFe{chave}\">\
             <ide><cUF>13</cUF><cNF>00000123</cNF><natOp>Venda de mercadoria</natOp><mod>{}</mod><serie>1</serie>\
             <nNF>123</nNF><dhEmi>{}</dhEmi><tpNF>1</tpNF><idDest>1</idDest><cMunFG>1302603</cMunFG>\
             <tpImp>{}</tpImp><tpEmis>{}</tpEmis><cDV>4</cDV><tpAmb>{}</tpAmb><finNFe>1</finNFe>\
             <indFinal>1</indFinal><indPres>1</indPres><procEmi>0</procEmi><verProc>1.0</verProc>{contingencia}</ide>\
             <emit><CNPJ>12345678000199</CNPJ><xNome>Empresa Amazônica de Eletrônicos Ltda</xNome>\
             <enderEmit><xLgr>Rua das Acácias</xLgr><nro>100</nro><xBairro>Adrianópolis</xBairro><cMun>1302603</cMun>\
             <xMun>Manaus</xMun><UF>AM</UF><CEP>69057000</CEP><cPais>1058</cPais><xPais>BRASIL</xPais>\
             <fone>92999998888</fone></enderEmit><IE>123456789</IE><CRT>3</CRT></emit>{destino}{}\
             <total><ICMSTot><vBC>{produtos}.00</vBC><vICMS>{icms}.00</vICMS><vICMSDeson>0.00</vICMSDeson><vFCP>0.00</vFCP>\
             <vBCST>0.00</vBCST><vST>0.00</vST><vFCPST>0.00</vFCPST><vFCPSTRet>0.00</vFCPSTRet><vProd>{produtos}.00</vProd>\
             <vFrete>0.00</vFrete><vSeg>0.00</vSeg><vDesc>0.00</vDesc><vII>0.00</vII><vIPI>{ipi}.00</vIPI>\
             <vIPIDevol>0.00</vIPIDevol><vPIS>0.00</vPIS><vCOFINS>0.00</vCOFINS><vOutro>0.00</vOutro><vNF>{nota}.00</vNF>\
             <vTotTrib>321.45</vTotTrib></ICMSTot>{}</total>{transporte}{}\
             <pag><detPag><tPag>01</tPag><vPag>{nota}.00</vPag></detPag></pag>\
             <infAdic><infCpl>{}</infCpl></infAdic></infNFe>{suplemento}</NFe>",
            self.modelo, self.emissao, self.tp_imp, self.tp_emis, self.ambiente,
            self.itens.concat(), self.totais, self.cobranca, self.inf_cpl,
        )
        .unwrap();
        if !self.protocolo {
            return xml;
        }
        let dia = &self.emissao[..10];
        format!(
            "<nfeProc xmlns=\"http://www.portalfiscal.inf.br/nfe\" versao=\"4.00\">{xml}<protNFe versao=\"4.00\"><infProt>\
             <tpAmb>1</tpAmb><verAplic>AM4.00</verAplic><chNFe>{chave}</chNFe><dhRecbto>{dia}T10:31:02-04:00</dhRecbto>\
             <nProt>113260000000001</nProt><cStat>100</cStat><xMotivo>Autorizado o uso da NF-e</xMotivo></infProt></protNFe>{}</nfeProc>",
            self.eventos
        )
    }
}

/// PDF lido e conferido: cabeçalho, tabela de referências e fluxos.
pub struct Pdf {
    pub bytes: Vec<u8>,
    pub objetos: BTreeMap<u32, Vec<u8>>,
}

/// Conteúdo de uma página.
pub struct Pagina {
    /// Largura e altura em milímetros.
    pub tamanho: (f32, f32),
    /// Textos na ordem do desenho, um por linha.
    pub texto: String,
    /// Operadores do desenho, sem compressão.
    pub desenho: String,
}

impl Pdf {
    pub fn ler(bytes: Vec<u8>) -> Self {
        assert!(bytes.starts_with(b"%PDF-"));
        assert!(bytes.ends_with(b"%%EOF") || bytes.ends_with(b"%%EOF\n"));
        let inicio = posicao(&bytes, b"startxref").expect("startxref");
        let xref: usize = numero(&bytes[inicio + 9..]);
        assert!(bytes[xref..].starts_with(b"xref"));
        let tabela = String::from_utf8_lossy(&bytes[xref..inicio]).into_owned();
        let mut objetos = BTreeMap::new();
        let entradas = tabela
            .lines()
            .skip(2)
            .take_while(|l| !l.starts_with("trailer"));
        for (id, entrada) in (0..).zip(entradas) {
            if !entrada.trim_end().ends_with('n') {
                continue;
            }
            let objeto = &bytes[entrada[..10].parse::<usize>().unwrap()..];
            assert!(
                objeto.starts_with(format!("{id} 0 obj").as_bytes()),
                "objeto {id}"
            );
            let fim = posicao(objeto, b"endobj").expect("endobj");
            objetos.insert(id, objeto[..fim].to_vec());
        }
        assert!(!objetos.is_empty());
        Self { bytes, objetos }
    }

    /// Bytes de um fluxo, descomprimidos. Confere o `/Length`.
    pub fn fluxo(&self, id: u32) -> Vec<u8> {
        let objeto = &self.objetos[&id];
        let inicio = posicao(objeto, b"stream\n").unwrap();
        let tamanho = numero(&objeto[posicao(objeto, b"/Length ").unwrap() + 8..]);
        let dados = &objeto[inicio + 7..][..tamanho];
        assert!(objeto[inicio + 7 + tamanho..].starts_with(b"\nendstream"));
        let mut saida = Vec::new();
        flate2::read::ZlibDecoder::new(dados)
            .read_to_end(&mut saida)
            .unwrap();
        saida
    }

    pub fn paginas(&self) -> Vec<Pagina> {
        let paginas = self
            .objetos
            .values()
            .map(|o| String::from_utf8_lossy(o).into_owned());
        let paginas = paginas.filter(|o| o.contains("/Type /Page\n") || o.contains("/Type /Page "));
        paginas
            .map(|pagina| {
                let caixa = pagina.split_once("/MediaBox [").unwrap().1;
                let caixa: Vec<f32> = caixa
                    .split_once(']')
                    .unwrap()
                    .0
                    .split_whitespace()
                    .map(|n| n.parse().unwrap())
                    .collect();
                let conteudo = pagina.split_once("/Contents ").unwrap().1;
                let desenho = self.fluxo(numero(conteudo.as_bytes()) as u32);
                let mm = |pontos: f32| pontos * 25.4 / 72.0;
                Pagina {
                    tamanho: (mm(caixa[2]), mm(caixa[3])),
                    texto: textos(&desenho).join("\n"),
                    desenho: desenho.iter().map(|&b| char::from(b)).collect(),
                }
            })
            .collect()
    }

    pub fn texto(&self) -> String {
        let paginas: Vec<String> = self.paginas().into_iter().map(|p| p.texto).collect();
        paginas.join("\n")
    }
}

pub fn posicao(bytes: &[u8], agulha: &[u8]) -> Option<usize> {
    bytes.windows(agulha.len()).position(|j| j == agulha)
}

fn numero(bytes: &[u8]) -> usize {
    let texto: String = bytes
        .iter()
        .map(|&b| char::from(b))
        .skip_while(|c| c.is_whitespace())
        .take_while(char::is_ascii_digit)
        .collect();
    texto.parse().unwrap()
}

/// Argumentos dos `Tj`, em texto literal ou hexadecimal, na codificação Latin-1.
fn textos(desenho: &[u8]) -> Vec<String> {
    let mut textos = Vec::new();
    let mut i = 0;
    while i < desenho.len() {
        let mut texto = String::new();
        match desenho[i] {
            b'(' => {
                i += 1;
                let mut nivel = 0;
                loop {
                    match desenho[i] {
                        b'\\' => {
                            i += 1;
                            match desenho[i] {
                                b'0'..=b'7' => {
                                    let octal = std::str::from_utf8(&desenho[i..i + 3]).unwrap();
                                    texto.push(char::from(u8::from_str_radix(octal, 8).unwrap()));
                                    i += 2;
                                }
                                c => texto.push(char::from(c)),
                            }
                        }
                        b'(' => {
                            nivel += 1;
                            texto.push('(');
                        }
                        b')' if nivel == 0 => break,
                        b')' => {
                            nivel -= 1;
                            texto.push(')');
                        }
                        c => texto.push(char::from(c)),
                    }
                    i += 1;
                }
            }
            b'<' => {
                let fim = i + posicao(&desenho[i..], b">").unwrap();
                let hexa = &desenho[i + 1..fim];
                texto.extend(hexa.chunks(2).map(|par| {
                    char::from(u8::from_str_radix(std::str::from_utf8(par).unwrap(), 16).unwrap())
                }));
                i = fim;
            }
            _ => {
                i += 1;
                continue;
            }
        }
        // Fora do Latin-1, os documentos só usam o travessão e as reticências.
        textos.push(texto.replace('\u{96}', "–").replace('\u{85}', "…"));
        i += 1;
    }
    textos
}
