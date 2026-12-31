//! DANFCE em bobina e em folha A4.

mod common;

use common::{Nota, Pdf, item};
use fiscal_pdf::*;

fn opcoes(paper: DanfcePaper) -> DanfceOptions {
    let mut options = DanfceOptions::default();
    options.paper = paper;
    options
}

fn gerar(nota: &Nota, options: &DanfceOptions) -> Pdf {
    let pdf = Pdf::ler(render_danfce_xml(&nota.xml(), options).unwrap());
    if let Ok(dir) = std::env::var("PDF_DIR") {
        std::fs::write(
            format!("{dir}/{:?}-{}.pdf", options.paper, nota.itens.len()),
            &pdf.bytes,
        )
        .unwrap();
    }
    pdf
}

fn confere(texto: &str, trechos: &[&str]) {
    for trecho in trechos {
        assert!(
            texto.lines().any(|l| l == *trecho),
            "falta {trecho:?} em {texto}"
        );
    }
}

#[test]
fn bobina_de_80_e_58_mm() {
    for (paper, largura) in [(DanfcePaper::Mm80, 80.0), (DanfcePaper::Mm58, 58.0)] {
        let pdf = gerar(&Nota::nfce(), &opcoes(paper));
        let paginas = pdf.paginas();
        assert_eq!(paginas.len(), 1);
        assert!((paginas[0].tamanho.0 - largura).abs() < 0.1);
        confere(
            &paginas[0].texto,
            &[
                "Valor a pagar R$",
                "1.050,00",
                "Dinheiro",
                "www.sefaz.am.gov.br/nfce/consulta",
                "CONSUMIDOR - CPF 123.456.789-09",
                "Protocolo de autorização: 113260000000001",
            ],
        );
        let chave: String = paginas[0]
            .texto
            .lines()
            .filter(|l| {
                l.split(' ')
                    .all(|bloco| bloco.len() == 4 && bloco.bytes().all(|b| b.is_ascii_digit()))
            })
            .collect::<String>()
            .replace(' ', "");
        assert_eq!(chave, common::CHAVE_NFCE);
        // O QR Code são retângulos, e não imagem.
        assert!(paginas[0].desenho.matches(" re\n").count() > 200);
        assert!(!paginas[0].desenho.contains(" Do"));
    }
}

/// Posição vertical de cada texto, em milímetros a partir do pé da página.
fn alturas(desenho: &str) -> Vec<f32> {
    let matrizes = desenho.lines().filter(|l| l.ends_with(" Tm"));
    matrizes
        .map(|l| l.split(' ').nth(5).unwrap().parse::<f32>().unwrap() * 25.4 / 72.0)
        .collect()
}

/// A página termina logo depois do conteúdo, com qualquer número de itens.
#[test]
fn altura_exata_da_bobina() {
    let mut anterior = 0.0;
    for quantidade in [1, 10, 100] {
        let mut nota = Nota::nfce();
        nota.itens = (1..=quantidade)
            .map(|n| item(n, "Café torrado 500 g", ""))
            .collect();
        let paginas = gerar(&nota, &opcoes(DanfcePaper::Mm80)).paginas();
        assert_eq!(paginas.len(), 1);
        let alturas = alturas(&paginas[0].desenho);
        let menor = alturas.iter().copied().fold(f32::MAX, f32::min);
        let maior = alturas.iter().copied().fold(0.0, f32::max);
        assert!((4.0..6.5).contains(&menor), "sobra de {menor} mm no pé");
        let altura = paginas[0].tamanho.1;
        assert!(
            (altura - maior) < 8.5,
            "sobra de {} mm no topo",
            altura - maior
        );
        assert!(altura > anterior);
        anterior = altura;
    }
}

#[test]
fn folha_a4_passa_para_outra_pagina() {
    let mut nota = Nota::nfce();
    nota.itens = (1..=80)
        .map(|n| item(n, "Café torrado 500 g", ""))
        .collect();
    let pdf = gerar(&nota, &opcoes(DanfcePaper::A4));
    let paginas = pdf.paginas();
    assert!(paginas.len() > 1);
    assert_eq!(pdf.texto().matches("Café torrado").count(), 80);
    for pagina in &paginas {
        assert!((pagina.tamanho.1 - 297.0).abs() < 0.1);
        assert!(
            alturas(&pagina.desenho)
                .iter()
                .all(|y| (14.0..285.0).contains(y))
        );
    }
}

#[test]
fn contingencia_offline_e_vias() {
    let mut nota = Nota::nfce();
    nota.tp_emis = 9;
    nota.protocolo = false;
    let mut options = opcoes(DanfcePaper::Mm80);
    options.copy_label = Some("Via do consumidor".into());
    let texto = gerar(&nota, &options).texto();
    confere(
        &texto,
        &["EMITIDA EM CONTINGÊNCIA", "Pendente de autorização"],
    );
    assert!(texto.replace('\n', " ").contains("Via do consumidor"));
    assert!(!texto.contains("SEM VALOR FISCAL"));
}

#[test]
fn homologacao_cancelamento_e_resumo() {
    let mut nota = Nota::nfce();
    nota.ambiente = 2;
    let mut options = opcoes(DanfcePaper::Mm58);
    options.cancelled = true;
    options.items = false;
    let texto = gerar(&nota, &options).texto();
    let corrido = texto.replace('\n', " ");
    assert!(
        corrido.contains("EMITIDA EM AMBIENTE DE HOMOLOGAÇÃO - SEM VALOR FISCAL"),
        "{corrido}"
    );
    confere(&texto, &["CANCELADA", "Qtde. total de itens"]);
    assert!(!texto.contains("Notebook"));
}

/// Com vNFTot, a diferença para o vNF aparece no cupom, e o total confere.
#[test]
fn reforma_no_total() {
    let mut nota = Nota::rtc();
    nota.modelo = 65;
    let texto = gerar(&nota, &opcoes(DanfcePaper::Mm80)).texto();
    confere(
        &texto,
        &["IBS, CBS e IS R$", "42,60", "1.092,60", "CBS R$", "41,60"],
    );
}

#[test]
fn recusa_nota_do_outro_modelo() {
    let nfe = Nota::nfe().xml();
    let nfce = Nota::nfce().xml();
    let danfce = render_danfce_xml(&nfe, &DanfceOptions::default()).unwrap_err();
    assert!(danfce.to_string().contains("a nota é do modelo 55"));
    let danfe = render_danfe_xml(&nfce, &DanfeOptions::default()).unwrap_err();
    assert!(danfe.to_string().contains("a nota é do modelo 65"));
}
