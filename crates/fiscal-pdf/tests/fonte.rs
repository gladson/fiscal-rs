//! Fonte TrueType embutida, com uma fonte sintética montada no próprio teste.
#![cfg(feature = "embed-fonts")]

mod common;

use common::{Nota, Pdf, posicao};
use fiscal_pdf::*;

/// Glifos de U+0020 a U+00FF, mais o `.notdef`.
const GLIFOS: u16 = 0xe0 + 1;

fn be(valores: &[i32]) -> Vec<u8> {
    valores
        .iter()
        .flat_map(|v| (*v as i16).to_be_bytes())
        .collect()
}

/// Fonte com um retângulo em cada glifo, todos com a mesma largura.
fn fonte(largura: i32) -> Vec<u8> {
    // Um contorno com quatro pontos na curva, em deltas de 16 bits.
    let mut glifo = be(&[1, 0, 0, 400, 700, 3, 0]);
    glifo.extend([1; 4]);
    glifo.extend(be(&[0, 400, 0, -400, 0, 0, 700, 0]));
    let glifos = i32::from(GLIFOS);

    let mut cmap = be(&[0, 1, 3, 1, 0, 12]);
    cmap.extend(be(&[6, 10 + 2 * (glifos - 1), 0, 0x20, glifos - 1]));
    cmap.extend(be(&(1..glifos).collect::<Vec<_>>()));
    let mut head = vec![0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x5f, 0x0f, 0x3c, 0xf5];
    head.extend(be(&[
        0, 1000, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 400, 700, 0, 8, 2, 0, 0,
    ]));
    let mut hhea = vec![0, 1, 0, 0];
    hhea.extend(be(&[
        800, -200, 0, largura, 0, 0, 400, 1, 0, 0, 0, 0, 0, 0, 0, glifos,
    ]));
    let mut maxp = vec![0, 1, 0, 0];
    maxp.extend(be(&[glifos, 4, 1, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0]));
    let passo = glifo.len() as i32 / 2;

    let tabelas: [(&[u8; 4], Vec<u8>); 7] = [
        (b"cmap", cmap),
        (b"glyf", glifo.repeat(GLIFOS.into())),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", be(&[largura, 0]).repeat(GLIFOS.into())),
        (
            b"loca",
            be(&(0..=glifos).map(|n| n * passo).collect::<Vec<_>>()),
        ),
        (b"maxp", maxp),
    ];
    let mut arquivo = vec![0, 1, 0, 0];
    arquivo.extend(be(&[tabelas.len() as i32, 64, 2, 48]));
    let mut posicao = 12 + 16 * tabelas.len();
    for (nome, dados) in &tabelas {
        arquivo.extend(*nome);
        arquivo.extend([0; 4]);
        arquivo.extend((posicao as u32).to_be_bytes());
        arquivo.extend((dados.len() as u32).to_be_bytes());
        posicao += dados.len().next_multiple_of(4);
    }
    for (_, mut dados) in tabelas {
        dados.resize(dados.len().next_multiple_of(4), 0);
        arquivo.extend(dados);
    }
    arquivo
}

fn gerar(fontes: Option<EmbeddedFonts>) -> Pdf {
    let mut options = DanfeOptions::default();
    options.fonts = fontes;
    Pdf::ler(render_danfe_xml(&Nota::nfe().xml(), &options).unwrap())
}

fn quantos(pdf: &Pdf, trecho: &[u8]) -> usize {
    let objetos = pdf.objetos.values();
    objetos.filter(|o| posicao(o, trecho).is_some()).count()
}

#[test]
fn fonte_informada_substitui_as_padrao() {
    let regular = fonte(500);
    let pdf = gerar(Some(EmbeddedFonts::new(regular.clone(), None)));
    assert_eq!(quantos(&pdf, b"/FontFile2"), 1);
    assert_eq!(quantos(&pdf, b"/Identity-H"), 1);
    assert_eq!(quantos(&pdf, b"/Helvetica"), 0);
    assert_eq!(quantos(&pdf, b"/Courier"), 0);

    let pdf = gerar(Some(EmbeddedFonts::new(regular, Some(fonte(600)))));
    assert_eq!(quantos(&pdf, b"/FontFile2"), 2);

    let pdf = gerar(None);
    assert_eq!(quantos(&pdf, b"/FontFile2"), 0);
    assert_eq!(quantos(&pdf, b"/Helvetica"), 2);
}

#[test]
fn recusa_fonte_invalida() {
    // Sem o glifo de `A`, o DANFE sairia em branco.
    let mut sem_alfabeto = fonte(500);
    let cmap = posicao(&sem_alfabeto, &be(&[6, 458, 0, 0x20])).unwrap();
    sem_alfabeto[cmap + 6] = 0x30;
    for arquivo in [b"nao e fonte".to_vec(), sem_alfabeto] {
        let mut options = DanfeOptions::default();
        options.fonts = Some(EmbeddedFonts::new(arquivo, None));
        let erro = render_danfe_xml(&Nota::nfe().xml(), &options).unwrap_err();
        assert!(matches!(erro, PdfError::InvalidFont(_)), "{erro}");
    }
}
