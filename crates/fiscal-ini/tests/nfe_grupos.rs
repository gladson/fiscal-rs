//! Grupos menos comuns da NF-e, cada um sobre a mesma nota mínima e validado no XSD.
#![cfg(feature = "nfe")]

mod comum;

use comum::validar_nfe;
use fiscal_ini::{nfe_ini_to_xml, parse_nfe_ini};

const CHAVE: &str = "35270212345678000195550010000040201123456784";
const ICMS: &str = "[ICMS001]\norig=0\nCST=00\nmodBC=3\nvBC=100,00\npICMS=18\nvICMS=18,00\n";
const PIS_COFINS: &str = "[PIS001]\nCST=07\n[COFINS001]\nCST=07\n";

/// Partes da nota que cada caso troca. O que não for trocado fica com o valor comum.
struct Caso {
    ide: &'static str,
    crt: u8,
    produto: String,
    tributos: String,
    resto: String,
}

impl Default for Caso {
    fn default() -> Self {
        Self {
            ide: "finNFe=1\nindPres=9\nindIntermed=0",
            crt: 3,
            produto: String::new(),
            tributos: format!("{ICMS}{PIS_COFINS}"),
            resto: String::new(),
        }
    }
}

impl Caso {
    fn ini(&self) -> String {
        let (ide, crt) = (self.ide, self.crt);
        let (produto, tributos, resto) = (&self.produto, &self.tributos, &self.resto);
        format!(
            "[Identificacao]\nnatOp=Venda\nmod=55\nserie=1\nnNF=10\ndhEmi=10/03/2027 09:15:00\n\
             tpNF=1\nidDest=1\ntpImp=1\ntpEmis=1\ntpAmb=1\nindFinal=0\nprocEmi=0\nverProc=ERP\n\
             {ide}\n\
             [Emitente]\nCRT={crt}\nCNPJCPF=12345678000195\nxNome=Metalurgica Horizonte\n\
             IE=110042490114\nIM=998877\nxLgr=Rua A\nnro=1\nxBairro=Centro\ncMun=3550308\n\
             xMun=Sao Paulo\nUF=SP\nCEP=01310100\n\
             [Destinatario]\nCNPJCPF=98765432000198\nxNome=Construtora Aurora\nindIEDest=9\n\
             xLgr=Rua B\nnro=2\nxBairro=Centro\ncMun=3550308\nxMun=Sao Paulo\nUF=SP\n\
             CEP=01310100\ncPais=1058\nxPais=Brasil\n\
             [Produto001]\ncProd=1\ncEAN=SEM GTIN\nxProd=Produto\nNCM=72142000\nCFOP=5102\n\
             uCom=UN\nqCom=1\nvUnCom=100\nvProd=100,00\ncEANTrib=SEM GTIN\nuTrib=UN\nqTrib=1\n\
             vUnTrib=100\n{produto}\n{tributos}\n[Transportador]\nmodFrete=9\n\
             [pag001]\ntPag=90\nvPag=0\n{resto}"
        )
    }
}

fn gerar(nome: &str, caso: &Caso, trechos: &[&str]) {
    let ini = caso.ini();
    let xml = nfe_ini_to_xml(&ini)
        .unwrap_or_else(|e| panic!("{nome}: {e}\n{ini}"))
        .xml;
    if let Err(erros) = validar_nfe(&xml) {
        panic!("{nome}: {erros:#?}\n{xml}");
    }
    for trecho in trechos {
        assert!(xml.contains(trecho), "{nome}: falta {trecho}\n{xml}");
    }
}

#[test]
fn tributos_do_simples_nacional() {
    for (icms, trecho) in [
        (
            "CSOSN=101\npCredSN=2,5\nvCredICMSSN=2,50",
            "<vCredICMSSN>2.50</vCredICMSSN>",
        ),
        ("CSOSN=400", "<CSOSN>400</CSOSN>"),
        (
            "CSOSN=202\nmodBCST=4\npMVAST=40\nvBCST=140\npICMSST=18\nvICMSST=25,20",
            "<vICMSST>25.20</vICMSST>",
        ),
        (
            "CSOSN=900\nmodBC=3\nvBC=100\npICMS=18\nvICMS=18",
            "<vICMS>18.00</vICMS>",
        ),
    ] {
        let caso = Caso {
            crt: 1,
            tributos: format!("[ICMS001]\norig=0\n{icms}\n{PIS_COFINS}"),
            ..Caso::default()
        };
        gerar(icms, &caso, &[trecho]);
    }
}

#[test]
fn tributos_do_regime_normal() {
    for (icms, trecho) in [
        (
            "CST=40\nvICMSDeson=18,00\nmotDesICMS=9",
            "<vICMSDeson>18.00</vICMSDeson>",
        ),
        ("CST=41", "<CST>41</CST>"),
        (
            "CST=00\nmodBC=3\nvBC=100\npICMS=18\nvICMS=18\npFCP=2\nvFCP=2",
            "<vFCP>2.00</vFCP>",
        ),
        ("CST=60", "<CST>60</CST>"),
        (
            "CST=90\nmodBC=3\nvBC=100\npICMS=18\nvICMS=18",
            "<CST>90</CST>",
        ),
    ] {
        let caso = Caso {
            tributos: format!("[ICMS001]\norig=0\n{icms}\n{PIS_COFINS}"),
            ..Caso::default()
        };
        gerar(icms, &caso, &[trecho]);
    }
    let por_unidade = Caso {
        tributos: format!(
            "{ICMS}[IPI001]\ncEnq=999\nCST=50\nqUnid=1\nvUnid=0,2900\nvIPI=0,29\n\
             [PIS001]\nCST=03\nqBCProd=1\nvAliqProd=0,2900\nvPIS=0,29\n\
             [COFINS001]\nCST=03\nqBCProd=1\nvAliqProd=1,1500\nvCOFINS=1,15\n"
        ),
        ..Caso::default()
    };
    gerar(
        "por unidade",
        &por_unidade,
        &[
            "<vAliqProd>0.2900</vAliqProd>",
            "<vUnid>0.2900</vUnid>",
            "<vIPI>0.29</vIPI>",
        ],
    );
    let st = Caso {
        tributos: format!(
            "{ICMS}[PISST001]\nvBC=100\npPIS=1,65\nvPIS=1,65\nindSomaPISST=0\n\
             [COFINSST001]\nvBC=100\npCOFINS=7,6\nvCOFINS=7,60\nindSomaCOFINSST=0\n"
        ),
        ..Caso::default()
    };
    gerar("PIS e COFINS ST", &st, &["<PISST>", "<COFINSST>"]);
}

#[test]
fn servico_com_issqn_e_retencoes() {
    let caso = Caso {
        tributos: format!(
            "[ISSQN001]\nvBC=100\nvAliq=5\nvISSQN=5\ncMunFG=3550308\ncListServ=14.01\nindISS=1\n\
             indIncentivo=2\nvISSRet=5\n{PIS_COFINS}"
        ),
        resto: "[ISSQNtot]\ndCompet=10/03/2027\nvServ=100\nvBC=100\nvISS=5\nvISSRet=5\n\
                [retTrib]\nvRetPIS=0,65\nvRetCOFINS=3\nvRetCSLL=1\n"
            .into(),
        ..Caso::default()
    };
    gerar(
        "ISSQN",
        &caso,
        &["<vISSQN>5.00</vISSQN>", "<vRetPIS>0.65</vRetPIS>"],
    );
    let sem_total = Caso {
        resto: String::new(),
        ..caso
    };
    let erro = parse_nfe_ini(&sem_total.ini()).unwrap_err();
    assert_eq!(erro.secao, "ISSQNtot");
}

#[test]
fn detalhes_do_produto() {
    let importacao = "[DI001001]\nnDI=2700012345\ndDI=01/02/2027\nxLocDesemb=Santos\n\
        UFDesemb=SP\ndDesemb=03/02/2027\ntpViaTransp=1\nvAFRMM=12,50\ntpIntermedio=1\n\
        cExportador=EX1\n[LADI001001001]\nnAdicao=1\nnSeqAdic=1\ncFabricante=FB1\n\
        [II001]\nvBC=100\nvDespAdu=1\nvII=14\nvIOF=0\n";
    let lote = "[Medicamento001]\ncProdANVISA=1234567890123\nvPMC=150,90\n\
        [rastro001001]\nnLote=L1\nqLote=1,500\ndFab=01/01/2027\ndVal=01/01/2029\n";
    let veiculo = "[Veiculo001]\ntpOp=1\nchassi=9BWZZZ377VT004251\ncCor=0001\nxCor=Prata\n\
        pot=0100\ncilin=1600\npesoL=1000\npesoB=1400\nnSerie=000000001\ntpComb=02\n\
        nMotor=ABC123\nCMT=2000\ndist=2500\nanoMod=2027\nanoFab=2027\ntpPint=M\ntpVeic=06\n\
        espVeic=1\nVIN=N\ncondVeic=1\ncMod=123456\ncCorDENATRAN=10\nlota=5\ntpRest=0\n";
    let arma = "[Arma001001]\ntpArma=0\nnSerie=A1\nnCano=C1\ndescr=Arma de uso permitido\n";
    let combustivel = "[Combustivel001]\ncProdANP=820101034\ndescANP=OLEO DIESEL B S10\n\
        UFCons=SP\npBio=15\n[origComb001001]\nindImport=0\ncUFOrig=35\npOrig=100\n\
        [encerrante001]\nnBico=1\nnTanque=2\nvEncIni=10,5\nvEncFin=11,5\n";
    let exportacao = "[detExport001001]\nnDraw=20270000001\n";
    let credito = "[gCred001001]\ncCredPresumido=SP000001\npCredPresumido=1,5\n\
        vCredPresumido=1,50\n";
    let devolucao = "[impostoDevol001]\npDevol=100\nvIPIDevol=3,20\n";
    for (nome, detalhes, trecho) in [
        ("importação", importacao, "<dDesemb>2027-02-03</dDesemb>"),
        ("medicamento", lote, "<vPMC>150.90</vPMC>"),
        ("veículo", veiculo, "<chassi>9BWZZZ377VT004251</chassi>"),
        ("arma", arma, "<nCano>C1</nCano>"),
        ("combustível", combustivel, "<pBio>15.0000</pBio>"),
        ("exportação", exportacao, "<nDraw>20270000001</nDraw>"),
        (
            "crédito presumido",
            credito,
            "<vCredPresumido>1.50</vCredPresumido>",
        ),
        ("devolução de IPI", devolucao, "<vIPIDevol>3.20</vIPIDevol>"),
    ] {
        let caso = Caso {
            tributos: format!("{ICMS}{PIS_COFINS}{detalhes}"),
            ..Caso::default()
        };
        gerar(nome, &caso, &[trecho]);
    }
    let chaves = Caso {
        produto: "CEST=1005000\nNVE=AB0001\nEXTIPI=01\ncBenef=SP123456\n\
                  nFCI=B01F70AF-10BF-4B1F-848C-65FF57F616FE\nvSeg=1,10\nvOutro=0,29\nvDesc=5"
            .into(),
        ..Caso::default()
    };
    gerar(
        "chaves do produto",
        &chaves,
        &["<vOutro>0.29</vOutro>", "<NVE>AB0001</NVE>"],
    );
}

#[test]
fn referencias_e_grupos_finais() {
    let caso = Caso {
        ide: "finNFe=4\nindPres=2\nindIntermed=1",
        resto: format!(
            "[NFRef001]\nrefNFe={CHAVE}\n\
             [NFRef002]\nTipo=NF\ncUF=35\nAAMM=2701\nCNPJ=11222333000181\nmod=01\nSerie=1\nnNF=7\n\
             [NFRef003]\nTipo=ECF\nModECF=2D\nnECF=1\nnCOO=5\n\
             [Retirada]\nCNPJCPF=11222333000181\nxLgr=Rua C\nnro=3\nxBairro=Centro\n\
             cMun=3550308\nxMun=Sao Paulo\nUF=SP\n\
             [infIntermed]\nCNPJ=11222333000181\nidCadIntTran=loja-1\n\
             [Exporta]\nUFSaidaPais=SP\nxLocExporta=Santos\n\
             [Compra]\nxNEmp=NE1\nxPed=P1\nxCont=C1\n\
             [procRef001]\nnProc=123\nindProc=0\n[ObsFisco001]\nxCampo=A\nxTexto=B\n\
             [cana]\nsafra=2026/2027\nref=03/2027\nqTotMes=10\nqTotAnt=0\nqTotGer=10\nvFor=100\n\
             vTotDed=1\nvLiqFor=99\n[forDia001]\ndia=1\nqtde=10\n[deduc001]\nxDed=Taxa\nvDed=1\n"
        ),
        ..Caso::default()
    };
    gerar(
        "referências",
        &caso,
        &[
            "<AAMM>2701</AAMM>",
            "<nCOO>5</nCOO>",
            "<vLiqFor>99.00</vLiqFor>",
        ],
    );
}

#[test]
fn contingencia_exige_data_e_motivo() {
    let caso = |ide| Caso {
        ide,
        ..Caso::default()
    };
    let com_motivo = "finNFe=1\nindPres=9\nindIntermed=0\ndhCont=10/03/2027 09:00:00\n\
        xJust=Sem comunicacao com a SEFAZ";
    let ini = caso(com_motivo).ini().replace("tpEmis=1", "tpEmis=5");
    let xml = nfe_ini_to_xml(&ini).unwrap_or_else(|e| panic!("{e}")).xml;
    validar_nfe(&xml).unwrap_or_else(|e| panic!("{e:#?}\n{xml}"));
    assert!(xml.contains("<dhCont>2027-03-10T09:00:00-03:00</dhCont>"));

    let erro = parse_nfe_ini(&caso(com_motivo).ini()).unwrap_err();
    assert_eq!(erro.chave.as_deref(), Some("tpEmis"));
}

#[test]
fn grupos_da_reforma_tributaria() {
    let ad_valorem = |ajuste: &str| {
        format!(
            "[IBSCBS001]\nCST=200\ncClassTrib=200001\n[gIBSCBS001]\nvBC=82,00\nvIBS=0,05\n\
             [gIBSUF001]\npIBSUF=0,1\nvIBSUF=0,05\n{ajuste}\n[gIBSMun001]\npIBSMun=0\nvIBSMun=0\n\
             {ajuste}\n[gCBS001]\npCBS=0,9\nvCBS=0,44\n{ajuste}\n"
        )
    };
    let regular = "[gTribRegular001]\nCSTReg=000\ncClassTribReg=000001\npAliqEfetRegIBSUF=0,1\n\
        vTribRegIBSUF=0,08\npAliqEfetRegIBSMun=0\nvTribRegIBSMun=0\npAliqEfetRegCBS=0,9\n\
        vTribRegCBS=0,74\n";
    let mono = "[IBSCBS001]\nCST=620\ncClassTrib=620001\n[gIBSCBSMono001]\n\
        vTotIBSMonoItem=0,01\nvTotCBSMonoItem=0,02\n";
    let seletivo = "[IS001]\nCSTIS=000\ncClassTribIS=000001\nvBCIS=100\npIS=1\nvIS=1,00\n";
    for (nome, grupos, trecho) in [
        (
            "redução de alíquota",
            ad_valorem("pRedAliq=60\npAliqEfet=0,04"),
            "<pRedAliq>60",
        ),
        (
            "diferimento",
            ad_valorem("pDif=100\nvDif=0,08"),
            "<vDif>0.08</vDif>",
        ),
        (
            "devolução",
            ad_valorem("vDevTrib=0,01"),
            "<vDevTrib>0.01</vDevTrib>",
        ),
        (
            "tributação regular",
            ad_valorem("") + regular,
            "<vTribRegCBS>0.74</vTribRegCBS>",
        ),
        (
            "monofásico",
            mono.to_owned(),
            "<vTotCBSMonoItem>0.02</vTotCBSMonoItem>",
        ),
        (
            "compra governamental",
            ad_valorem("")
                + "[gTribCompraGov001]\npAliqIBSUF=0,1\nvTribIBSUF=0,08\npAliqIBSMun=0\n\
                   vTribIBSMun=0\npAliqCBS=0,9\nvTribCBS=0,74\n",
            "<vTribCBS>0.74</vTribCBS>",
        ),
        (
            "crédito presumido",
            ad_valorem("")
                + "[gCredPresOper001]\nvBCCredPres=82\ncCredPres=01\n\
                   [gIBSCredPres001]\npCredPres=1\nvCredPres=0,82\n\
                   [gCBSCredPres001]\npCredPres=1\nvCredPresCondSus=0,82\n",
            "<vCredPresCondSus>0.82</vCredPresCondSus>",
        ),
        (
            "estorno de crédito",
            ad_valorem("") + "[gEstornoCred001]\nvIBSEstCred=0,29\nvCBSEstCred=1\n",
            "<vIBSEstCred>0.29</vIBSEstCred>",
        ),
        (
            "transferência de crédito",
            "[IBSCBS001]\nCST=800\ncClassTrib=800001\n[gTransfCred001]\ncompetApur=2027-02\nvIBS=1\nvCBS=0,29\n"
                .to_owned(),
            "<gTransfCred>",
        ),
        (
            "ajuste de competência",
            "[IBSCBS001]\nCST=811\ncClassTrib=811001\n[gAjusteCompet001]\n\
             competApur=2027-02\nvIBS=1\nvCBS=0,29\n"
                .to_owned(),
            "<competApur>2027-02</competApur>",
        ),
        ("imposto seletivo", seletivo.to_owned(), "<vIS>1.00</vIS>"),
    ] {
        let caso = Caso {
            tributos: format!("{ICMS}{PIS_COFINS}{grupos}"),
            ..Caso::default()
        };
        gerar(nome, &caso, &[trecho]);
    }
}

/// Os detalhes sairiam na forma antiga do grupo, que o XSD atual rejeita.
#[test]
fn detalhe_do_monofasico_e_recusado() {
    let caso = Caso {
        tributos: format!(
            "{ICMS}{PIS_COFINS}[IBSCBS001]\nCST=620\ncClassTrib=620001\n[gIBSCBSMono001]\n\
             vTotIBSMonoItem=1\nvTotCBSMonoItem=2\nqBCMono=1\n"
        ),
        ..Caso::default()
    };
    let erro = parse_nfe_ini(&caso.ini()).unwrap_err();
    assert_eq!(erro.chave.as_deref(), Some("qBCMono"));
}

/// O montador oficial usa o valor do produto como base do ICMS. Uma base diferente é recusada:
/// aceitar faria a nota sair com outro valor.
#[test]
fn base_do_icms_diferente_do_produto_e_recusada() {
    let caso = Caso {
        tributos: format!(
            "[ICMS001]\norig=0\nCST=20\nmodBC=3\npRedBC=10\nvBC=90\npICMS=18\nvICMS=16,20\n\
             {PIS_COFINS}"
        ),
        ..Caso::default()
    };
    let erro = parse_nfe_ini(&caso.ini()).unwrap_err();
    assert_eq!(
        (erro.secao.as_str(), erro.chave.as_deref()),
        ("ICMS001", Some("vBC"))
    );
    assert!(
        erro.motivo.contains("o montador oficial gera \"100.00\""),
        "{erro}"
    );
}
