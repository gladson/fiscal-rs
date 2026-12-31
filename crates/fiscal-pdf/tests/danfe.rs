//! DANFE em folha A4.

mod common;

use common::{CHAVE_NFE, IBS_CBS, Nota, Pagina, Pdf, item};
use fiscal_core::newtypes::Cents;
use fiscal_pdf::*;

const DESCRICAO: &str = "Cabo de rede blindado categoria 6A com conectores RJ-45, 30 metros, azul";

fn gerar(nota: &Nota, options: &DanfeOptions) -> Pdf {
    Pdf::ler(render_danfe_xml(&nota.xml(), options).unwrap())
}

fn itens(quantidade: usize, reforma: &str) -> Vec<String> {
    let numeros = 1..=quantidade;
    numeros.map(|n| item(n, DESCRICAO, reforma)).collect()
}

/// Todos os trechos estão no texto, cada um em uma linha.
fn confere(texto: &str, trechos: &[&str]) {
    let linhas: Vec<&str> = texto.lines().collect();
    for trecho in trechos {
        assert!(linhas.contains(trecho), "falta {trecho:?} em {linhas:#?}");
    }
}

fn a4(pagina: &Pagina) -> bool {
    (pagina.tamanho.0 - 210.0).abs() < 0.1 && (pagina.tamanho.1 - 297.0).abs() < 0.1
}

#[test]
fn modelo_do_manual() {
    let pdf = gerar(&Nota::nfe(), &DanfeOptions::default());
    let paginas = pdf.paginas();
    assert_eq!(paginas.len(), 1);
    assert!(a4(&paginas[0]));
    let texto = &paginas[0].texto;
    confere(
        texto,
        &[
            "Empresa Amazônica de Eletrônicos Ltda",
            "Rua das Acácias, 100",
            "12.345.678/0001-99",
            "Nº 000.000.123",
            "SÉRIE 001",
            "FOLHA 1/1",
            "1327 0312 3456 7800 0199 5500 1000 0001 2310 0000 1234",
            "113260000000001 - 05/10/2026 10:31:02",
            "Comércio de Informática São João Ltda",
            "98.765.432/0001-98",
            "001   05/11/2026   R$ 525,00",
            "CÁLCULO DO IMPOSTO",
            "1.050,00",
            "Transportes Rio Negro",
            "0 - Remetente (CIF)",
            "12,000",
            "P001",
            "Notebook 14 polegadas",
            "84713012",
            "000",
            "5102",
            "18,00",
            "Pedido 4567. Entrega em horário comercial.",
        ],
    );
    // Autorizada em produção e sem tributos da reforma.
    for ausente in [
        "SEM VALOR FISCAL",
        "TOTAL DO IBS / CBS / IS",
        "CÁLCULO DO ISSQN",
    ] {
        assert!(!texto.contains(ausente), "{ausente}");
    }
}

#[test]
fn modelo_da_nt_2026_010() {
    let texto = gerar(&Nota::rtc(), &DanfeOptions::default()).texto();
    confere(
        &texto,
        &[
            "3 - REGIME NORMAL",
            "TIPO DE REGIME DE APURAÇÃO DO IBS E DA CBS",
            "TOTAL DOS PRODUTOS E TOTAL DA NOTA",
            "TOTAL DO ICMS / IPI",
            "TOTAL DO IBS / CBS / IS",
            "VALOR DO IBS MUNICÍPIO",
            "BASES DE CÁLCULO",
            // Com gRed, sai a alíquota efetiva, e não os 10,4% de pCBS.
            "4,16%",
            "0,05%",
            "41,60",
            // Preço comercial: 1.000,00 mais 42,60 de IBS e CBS, em duas unidades.
            "1.042,60",
            "521,30",
            "1.092,60",
        ],
    );
    assert!(texto.contains("[cClassTrib"));
    assert!(!texto.contains("10,40%"));
    assert!(!texto.contains("MONOFÁSICO"));
}

#[test]
fn escolha_do_modelo() {
    let rtc = |nota: &Nota, layout| {
        let mut options = DanfeOptions::default();
        options.layout = layout;
        gerar(nota, &options)
            .texto()
            .contains("TOTAL DO IBS / CBS / IS")
    };
    let mut nota = Nota::nfe();
    assert!(!rtc(&nota, DanfeLayout::Auto));
    assert!(rtc(&nota, DanfeLayout::Rtc));
    assert!(!rtc(&Nota::rtc(), DanfeLayout::Classic));
    // A NT entra em produção em 01/12/2026, mesmo para nota sem IBS e CBS.
    nota.emissao = "2026-12-01T00:00:00-04:00";
    assert!(rtc(&nota, DanfeLayout::Auto));
}

/// No modelo do Manual os preços são os do XML, e o total é o vNFTot.
#[test]
fn preco_comercial_so_no_modelo_novo() {
    let mut options = DanfeOptions::default();
    options.layout = DanfeLayout::Classic;
    let texto = gerar(&Nota::rtc(), &options).texto();
    confere(&texto, &["500,00", "1.000,00", "1.092,60"]);
    assert!(!texto.contains("1.042,60"));
}

#[test]
fn pagina_todos_os_itens_e_o_texto_longo() {
    let mut nota = Nota::nfe();
    nota.itens = itens(120, "");
    let palavras: Vec<String> = (0..900).map(|n| format!("t{n:03}")).collect();
    nota.inf_cpl = palavras.join(" ");
    let paginas = gerar(&nota, &DanfeOptions::default()).paginas();
    assert!(paginas.len() >= 3, "{}", paginas.len());
    let texto: String = paginas.iter().map(|p| format!("{}\n", p.texto)).collect();
    for n in 1..=120 {
        let codigo = format!("P{n:03}");
        assert_eq!(
            texto.lines().filter(|l| **l == codigo).count(),
            1,
            "{codigo}"
        );
    }
    let impressas: Vec<&str> = texto
        .split_whitespace()
        .filter(|p| p.starts_with('t') && p[1..].parse::<u16>().is_ok())
        .collect();
    assert_eq!(impressas, palavras);
    for (i, pagina) in paginas.iter().enumerate() {
        let folha = format!("FOLHA {}/{}", i + 1, paginas.len());
        // O cabeçalho com a chave se repete, e o canhoto, não.
        confere(&pagina.texto, &[&folha, "CHAVE DE ACESSO"]);
        assert_eq!(pagina.texto.contains("RECEBEMOS DE"), i == 0);
    }
}

#[test]
fn paisagem_pela_nota_ou_pela_opcao() {
    let mut nota = Nota::rtc();
    nota.itens = itens(30, IBS_CBS);
    let mut options = DanfeOptions::default();
    options.orientation = Some(Orientation::Landscape);
    let paginas = gerar(&nota, &options).paginas();
    assert!(paginas.iter().all(|p| p.tamanho.0 > p.tamanho.1));
    let codigos = |p: &Pagina| p.texto.matches("[Cód.").count();
    assert_eq!(paginas.iter().map(codigos).sum::<usize>(), 30);

    nota.tp_imp = 2;
    let pagina = &gerar(&nota, &DanfeOptions::default()).paginas()[0];
    assert!(pagina.tamanho.0 > pagina.tamanho.1);
    options.orientation = Some(Orientation::Portrait);
    assert!(a4(&gerar(&nota, &options).paginas()[0]));
}

/// Item que sozinho passa de uma folha é partido, sem perder texto nem travar.
#[test]
fn item_maior_que_a_folha() {
    let mut doc = DanfeDoc::from_xml(&Nota::nfe().xml()).unwrap();
    doc.items[0].notes = (0..400).map(|n| format!("linha {n:03}")).collect();
    let pdf = Pdf::ler(render_danfe(&doc, &DanfeOptions::default()).unwrap());
    let texto = pdf.texto();
    let linhas: Vec<&str> = texto.lines().filter(|l| l.starts_with("linha ")).collect();
    assert_eq!(linhas, doc.items[0].notes);
}

/// Muitas duplicatas: as que não cabem no quadro saem nos dados adicionais.
#[test]
fn nenhuma_duplicata_se_perde() {
    let mut nota = Nota::nfe();
    let parcela =
        |n| format!("<dup><nDup>{n:03}</nDup><dVenc>2026-12-05</dVenc><vDup>1.00</vDup></dup>");
    let parcelas: String = (1..=120).map(parcela).collect();
    nota.cobranca = format!("<cobr>{parcelas}</cobr>");
    let texto = gerar(&nota, &DanfeOptions::default()).texto();
    assert_eq!(texto.matches("05/12/2026").count(), 120);
}

#[test]
fn marca_dagua_de_cada_situacao() {
    let texto = |nota: &Nota, options: &DanfeOptions| gerar(nota, options).texto();
    let padrao = DanfeOptions::default();

    let mut nota = Nota::nfe();
    nota.ambiente = 2;
    confere(&texto(&nota, &padrao), &["SEM VALOR FISCAL"]);

    let mut nota = Nota::nfe();
    nota.protocolo = false;
    confere(
        &texto(&nota, &padrao),
        &["SEM VALOR FISCAL", "NF-e SEM AUTORIZAÇÃO DE USO"],
    );

    let mut nota = Nota::nfe();
    nota.eventos = format!(
        "<procEventoNFe versao=\"1.00\"><retEvento versao=\"1.00\"><infEvento><cStat>135</cStat>\
         <chNFe>{CHAVE_NFE}</chNFe><tpEvento>110111</tpEvento></infEvento></retEvento></procEventoNFe>"
    );
    confere(&texto(&nota, &padrao), &["CANCELADA"]);

    let mut options = DanfeOptions::default();
    options.cancelled = true;
    options.watermark = Some("SEGUNDA VIA".into());
    confere(
        &texto(&Nota::nfe(), &options),
        &["CANCELADA", "SEGUNDA VIA"],
    );
}

/// Formulário de segurança: segundo código de barras e motivo da contingência.
#[test]
fn contingencia() {
    let mut nota = Nota::nfe();
    nota.tp_emis = 5;
    nota.protocolo = false;
    let pdf = gerar(&nota, &DanfeOptions::default());
    let texto = pdf.texto();
    // cUF, tpEmis, CNPJ, valor, ICMS destacado, sem ST, dia 05 e dígito.
    let codigo = texto
        .lines()
        .find(|l| l.starts_with("1359 8765 4320 0019 8000 0000 0105 0001 205"));
    assert_eq!(
        codigo.map(|c| c.replace(' ', "").len()),
        Some(36),
        "{texto}"
    );
    confere(&texto, &["CONTINGÊNCIA", "DADOS DA NF-E"]);
    assert!(
        texto
            .replace('\n', " ")
            .contains("Falha na internet do emitente"),
        "{texto}"
    );

    // SVC tem protocolo e sai como uma nota comum, com o motivo nos dados adicionais.
    nota.tp_emis = 6;
    nota.protocolo = true;
    let texto = gerar(&nota, &DanfeOptions::default()).texto();
    assert!(
        texto
            .replace('\n', " ")
            .contains("Falha na internet do emitente"),
        "{texto}"
    );
    assert!(!texto.lines().any(|l| l == "CONTINGÊNCIA"));
}

/// Combustível: ICMS monofásico e IBS e CBS por unidade, sem o símbolo de percentual.
#[test]
fn tributacao_por_unidade() {
    let mono = "<IBSCBS><CST>620</CST><cClassTrib>620001</cClassTrib><gIBSCBSMono><gMonoPadrao>\
        <qBCMono>2.0000</qBCMono><adRemIBS>0.1234</adRemIBS><adRemCBS>0.5678</adRemCBS>\
        <vIBSMono>0.25</vIBSMono><vCBSMono>1.14</vCBSMono></gMonoPadrao>\
        <vTotIBSMonoItem>0.25</vTotIBSMonoItem><vTotCBSMonoItem>1.14</vTotCBSMonoItem></gIBSCBSMono></IBSCBS>\
        <IS><CSTIS>000</CSTIS><cClassTribIS>000001</cClassTribIS><vBCIS>1000.00</vBCIS><pIS>2.5000</pIS>\
        <pISEspec>0.7500</pISEspec><uTrib>LT</uTrib><qTrib>2.0000</qTrib><vIS>26.50</vIS></IS>";
    let icms = "<ICMS61><orig>0</orig><CST>61</CST><qBCMonoRet>2.0000</qBCMonoRet>\
        <adRemICMSRet>1.3721</adRemICMSRet><vICMSMonoRet>2.74</vICMSMonoRet></ICMS61>";
    let mut combustivel = item(1, "Gasolina C comum", mono);
    let (inicio, fim) = (
        combustivel.find("<ICMS00>").unwrap(),
        combustivel.find("</ICMS00>").unwrap(),
    );
    combustivel.replace_range(inicio..fim + "</ICMS00>".len(), icms);
    let mut nota = Nota::rtc();
    nota.itens = vec![combustivel];
    let texto = gerar(&nota, &DanfeOptions::default()).texto();
    confere(
        &texto,
        &[
            "061",
            "ICMS MONO RETIDO",
            "1,3721",
            "2,74",
            "IBS MONO",
            "0,1234",
            "CBS MONO",
            "0,5678",
            "1,14",
            "IS POR UNIDADE",
            "0,75",
            "2,50%",
            "26,50",
        ],
    );
    assert!(!texto.contains("0,1234%"));
}

#[test]
fn codigo_de_barras_e_vetorial() {
    let desenho = &gerar(&Nota::nfe(), &DanfeOptions::default()).paginas()[0].desenho;
    // Início, 22 pares e verificador, com três barras cada, e quatro no fim.
    let mais_longo = desenho
        .split("\nf\n")
        .map(|trecho| {
            trecho
                .lines()
                .rev()
                .take_while(|l| l.ends_with(" re"))
                .count()
        })
        .max();
    assert_eq!(mais_longo, Some(24 * 3 + 4));
}

#[test]
fn qr_code_quando_esta_no_xml() {
    let xml = Nota::nfe().xml();
    let suplemento =
        "<infNFeSupl><qrCode>https://exemplo.gov.br/nfe?p=1</qrCode></infNFeSupl></NFe>";
    let com =
        render_danfe_xml(&xml.replace("</NFe>", suplemento), &DanfeOptions::default()).unwrap();
    let retangulos = |bytes: Vec<u8>| {
        Pdf::ler(bytes).paginas()[0]
            .desenho
            .matches(" re\n")
            .count()
    };
    let sem = render_danfe_xml(&xml, &DanfeOptions::default()).unwrap();
    assert!(retangulos(com) > retangulos(sem) + 200);
}

#[test]
fn logo_jpeg_vai_sem_recodificar() {
    // Só o cabeçalho: o leitor de PDF decodifica a imagem, e o crate, não.
    let jpeg = [0xff, 0xd8, 0xff, 0xc0, 0, 8, 8, 0, 40, 0, 80, 3];
    let mut options = DanfeOptions::default();
    options.logo = Some(jpeg.to_vec());
    let pdf = gerar(&Nota::nfe(), &options);
    let imagem = pdf
        .objetos
        .values()
        .find(|o| common::posicao(o, b"/DCTDecode").is_some());
    assert!(common::posicao(imagem.unwrap(), &jpeg).is_some());
    assert!(pdf.paginas()[0].desenho.contains("/Im0 Do"));

    options.logo = Some(b"GIF89a".to_vec());
    let erro = render_danfe_xml(&Nota::nfe().xml(), &options).unwrap_err();
    assert!(matches!(erro, PdfError::InvalidImage(_)));
}

#[test]
fn visualiza_antes_de_emitir() {
    let mut doc = DanfeDoc::default();
    doc.issuer.name = "Papelaria Exemplo".into();
    doc.total = Cents(1_500);
    let texto = Pdf::ler(render_danfe(&doc, &DanfeOptions::default()).unwrap()).texto();
    confere(&texto, &["Papelaria Exemplo", "15,00", "SEM VALOR FISCAL"]);
}

#[test]
fn recusa_xml_de_outro_documento() {
    for xml in ["", "<CTe/>", "<NFe><infNFe/></NFe>"] {
        let erro = render_danfe_xml(xml, &DanfeOptions::default()).unwrap_err();
        assert!(matches!(erro, PdfError::InvalidXml(_)), "{erro}");
    }
}

/// O mesmo XML dá sempre o mesmo arquivo.
#[test]
fn saida_deterministica_e_pequena() {
    let xml = Nota::rtc().xml();
    let gerar = || render_danfe_xml(&xml, &DanfeOptions::default()).unwrap();
    let pdf = gerar();
    assert_eq!(pdf, gerar());
    assert!(pdf.len() < 20_000, "{} bytes", pdf.len());
}
