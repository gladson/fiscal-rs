//! Fontes: as padrão do PDF, com WinAnsi, ou as informadas por quem chama.

use pdf_writer::{Name, Pdf, Ref};

/// Estilos usados nos documentos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Font {
    /// Helvetica.
    Regular,
    /// Helvetica-Bold.
    Bold,
    /// Courier.
    Mono,
}

impl Font {
    pub(crate) const ALL: [Self; 3] = [Self::Regular, Self::Bold, Self::Mono];

    pub(crate) fn resource(self) -> Name<'static> {
        Name(match self {
            Self::Regular => b"F1",
            Self::Bold => b"F2",
            Self::Mono => b"F3",
        })
    }

    fn base_name(self) -> Name<'static> {
        Name(match self {
            Self::Regular => b"Helvetica",
            Self::Bold => b"Helvetica-Bold",
            Self::Mono => b"Courier",
        })
    }
}

/// Fontes de um documento.
#[derive(Default)]
pub(crate) struct Fonts {
    #[cfg(feature = "embed-fonts")]
    pub(crate) embedded: Option<super::embedded::Embedded>,
}

impl Fonts {
    /// Largura do texto em milésimos do corpo da fonte.
    pub(crate) fn width(&self, font: Font, text: &str) -> f32 {
        #[cfg(feature = "embed-fonts")]
        if let Some(embedded) = &self.embedded {
            return embedded.width(font, text);
        }
        let total: u32 = text
            .chars()
            .map(|c| u32::from(standard_width(font, win_ansi(c))))
            .sum();
        total as f32
    }

    /// Bytes do texto na codificação da fonte.
    pub(crate) fn encode(&mut self, font: Font, text: &str) -> Vec<u8> {
        #[cfg(feature = "embed-fonts")]
        if let Some(embedded) = &mut self.embedded {
            return embedded.encode(font, text);
        }
        let _ = font;
        text.chars().map(win_ansi).collect()
    }

    /// Escreve os objetos das fontes. `next` devolve uma referência livre a cada chamada.
    pub(crate) fn write(
        self,
        pdf: &mut Pdf,
        next: &mut dyn FnMut() -> Ref,
    ) -> Result<Vec<(Font, Ref)>, crate::PdfError> {
        #[cfg(feature = "embed-fonts")]
        if let Some(embedded) = self.embedded {
            return embedded.write(pdf, next);
        }
        let refs: Vec<_> = Font::ALL.map(|font| (font, next())).into();
        for &(font, id) in &refs {
            pdf.type1_font(id)
                .base_font(font.base_name())
                .encoding_predefined(Name(b"WinAnsiEncoding"));
        }
        Ok(refs)
    }
}

fn standard_width(font: Font, byte: u8) -> u16 {
    let index = usize::from(byte.max(b' ') - b' ');
    match font {
        Font::Regular => HELVETICA[index],
        Font::Bold => HELVETICA_BOLD[index],
        Font::Mono => 600,
    }
}

/// Byte do caractere em WinAnsi. O que não existe na codificação sai como `?`.
fn win_ansi(c: char) -> u8 {
    match c {
        ' '..='~' | '\u{a0}'..='\u{ff}' => c as u8,
        '€' => 0x80,
        '‚' => 0x82,
        'ƒ' => 0x83,
        '„' => 0x84,
        '…' => 0x85,
        '†' => 0x86,
        '‡' => 0x87,
        'ˆ' => 0x88,
        '‰' => 0x89,
        'Š' => 0x8a,
        '‹' => 0x8b,
        'Œ' => 0x8c,
        'Ž' => 0x8e,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' | '‐' | '‑' | '−' => 0x96,
        '—' => 0x97,
        '˜' => 0x98,
        '™' => 0x99,
        'š' => 0x9a,
        '›' => 0x9b,
        'œ' => 0x9c,
        'ž' => 0x9e,
        'Ÿ' => 0x9f,
        c if c.is_whitespace() || c.is_control() => b' ',
        _ => b'?',
    }
}

/// Larguras da Helvetica em WinAnsi, dos bytes 32 a 255, em milésimos do corpo.
#[rustfmt::skip]
const HELVETICA: [u16; 224] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556,
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556,
    333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556,
    556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584, 350,
    556, 350, 222, 556, 333, 1000, 556, 556, 333, 1000, 667, 333, 1000, 350, 611, 350,
    350, 222, 222, 333, 333, 350, 556, 1000, 333, 1000, 500, 333, 944, 350, 500, 667,
    278, 333, 556, 556, 556, 556, 260, 556, 333, 737, 370, 556, 584, 333, 737, 333,
    400, 584, 333, 333, 333, 556, 537, 278, 333, 333, 365, 556, 834, 834, 834, 611,
    667, 667, 667, 667, 667, 667, 1000, 722, 667, 667, 667, 667, 278, 278, 278, 278,
    722, 722, 778, 778, 778, 778, 778, 584, 778, 722, 722, 722, 722, 667, 667, 611,
    556, 556, 556, 556, 556, 556, 889, 500, 556, 556, 556, 556, 278, 278, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 584, 611, 556, 556, 556, 556, 500, 556, 500,
];

/// Larguras da Helvetica-Bold, na mesma ordem.
#[rustfmt::skip]
const HELVETICA_BOLD: [u16; 224] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611,
    975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556,
    333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611,
    611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584, 350,
    556, 350, 278, 556, 500, 1000, 556, 556, 333, 1000, 667, 333, 1000, 350, 611, 350,
    350, 278, 278, 500, 500, 350, 556, 1000, 333, 1000, 556, 333, 944, 350, 500, 667,
    278, 333, 556, 556, 556, 556, 280, 556, 333, 737, 370, 556, 584, 333, 737, 333,
    400, 584, 333, 333, 333, 611, 556, 278, 333, 333, 365, 556, 834, 834, 834, 611,
    722, 722, 722, 722, 722, 722, 1000, 722, 667, 667, 667, 667, 278, 278, 278, 278,
    722, 722, 778, 778, 778, 778, 778, 584, 778, 722, 722, 722, 722, 667, 667, 611,
    556, 556, 556, 556, 556, 556, 889, 556, 556, 556, 556, 556, 278, 278, 278, 278,
    611, 611, 611, 611, 611, 611, 611, 584, 611, 611, 611, 611, 611, 556, 611, 556,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn larguras_das_fontes_padrao() {
        let fonts = Fonts::default();
        assert_eq!(
            fonts.width(Font::Regular, "DANFE"),
            722.0 + 667.0 + 722.0 + 611.0 + 667.0
        );
        assert_eq!(fonts.width(Font::Bold, "1,00"), 3.0 * 556.0 + 278.0);
        // As acentuadas têm a largura da letra sem acento.
        assert_eq!(
            fonts.width(Font::Regular, "çãé"),
            fonts.width(Font::Regular, "cae")
        );
        assert_eq!(fonts.width(Font::Mono, "ação"), 2400.0);
    }

    #[test]
    fn portugues_cabe_no_win_ansi() {
        let text = "ÁÂÃÀÇÉÊÍÓÔÕÚÜáâãàçéêíóôõúüºª§°–—…";
        assert!(!text.chars().map(win_ansi).any(|b| b == b'?'));
        assert_eq!(win_ansi('ç'), 0xe7);
        assert_eq!(win_ansi('漢'), b'?');
        assert_eq!(win_ansi('\n'), b' ');
    }
}
