//! Fontes TrueType informadas por quem chama, embutidas só com os glifos usados.

use std::collections::BTreeMap;

use pdf_writer::types::{CidFontType, FontFlags, SystemInfo, UnicodeCmap};
use pdf_writer::{Name, Pdf, Rect, Ref, Str};
use subsetter::GlyphRemapper;
use ttf_parser::Face;

use super::font::Font;
use crate::{EmbeddedFonts, PdfError};

const IDENTITY: SystemInfo = SystemInfo {
    registry: Str(b"Adobe"),
    ordering: Str(b"Identity"),
    supplement: 0,
};

pub(crate) struct Embedded {
    regular: Family,
    /// `None` usa a regular também no negrito.
    bold: Option<Family>,
}

/// Uma fonte e os glifos dela já usados no documento.
struct Family {
    data: Vec<u8>,
    metrics: Metrics,
    glyphs: BTreeMap<char, Glyph>,
    remapper: GlyphRemapper,
    /// Texto de cada glifo novo, para copiar e buscar no PDF.
    used: BTreeMap<u16, (char, f32)>,
}

#[derive(Clone, Copy)]
struct Glyph {
    id: u16,
    width: f32,
}

struct Metrics {
    bbox: [f32; 4],
    ascent: f32,
    descent: f32,
    cap_height: f32,
    italic_angle: f32,
}

impl Embedded {
    pub(crate) fn new(fonts: &EmbeddedFonts) -> Result<Self, PdfError> {
        Ok(Self {
            regular: Family::new(&fonts.regular)?,
            bold: fonts.bold.as_deref().map(Family::new).transpose()?,
        })
    }

    fn family(&self, font: Font) -> &Family {
        match (font, &self.bold) {
            (Font::Bold, Some(bold)) => bold,
            _ => &self.regular,
        }
    }

    pub(crate) fn width(&self, font: Font, text: &str) -> f32 {
        let family = self.family(font);
        text.chars().map(|c| family.glyph(c).width).sum()
    }

    pub(crate) fn encode(&mut self, font: Font, text: &str) -> Vec<u8> {
        let family = match (font, &mut self.bold) {
            (Font::Bold, Some(bold)) => bold,
            _ => &mut self.regular,
        };
        text.chars()
            .flat_map(|c| family.use_glyph(c).to_be_bytes())
            .collect()
    }

    pub(crate) fn write(
        self,
        pdf: &mut Pdf,
        next: &mut dyn FnMut() -> Ref,
    ) -> Result<Vec<(Font, Ref)>, PdfError> {
        let regular = self.regular.write(pdf, next, b"AAAAAA+Regular")?;
        let bold = match self.bold {
            Some(bold) => bold.write(pdf, next, b"AAAAAB+Bold")?,
            None => regular,
        };
        Ok(vec![
            (Font::Regular, regular),
            (Font::Bold, bold),
            (Font::Mono, regular),
        ])
    }
}

impl Family {
    fn new(data: &[u8]) -> Result<Self, PdfError> {
        let invalid = |motivo: &str| PdfError::InvalidFont(motivo.to_owned());
        let face = Face::parse(data, 0).map_err(|e| PdfError::InvalidFont(e.to_string()))?;
        if face.tables().glyf.is_none() {
            return Err(invalid("só são aceitas fontes TrueType, com a tabela glyf"));
        }
        if face.glyph_index('A').is_none() {
            return Err(invalid("a fonte não tem o alfabeto latino"));
        }
        let scale = 1000.0 / f32::from(face.units_per_em());
        let units = |v: i16| f32::from(v) * scale;
        let bbox = face.global_bounding_box();
        let glyph = |c: char| {
            let id = face.glyph_index(c)?;
            let width = f32::from(face.glyph_hor_advance(id)?) * scale;
            Some((c, Glyph { id: id.0, width }))
        };
        Ok(Self {
            metrics: Metrics {
                bbox: [bbox.x_min, bbox.y_min, bbox.x_max, bbox.y_max].map(units),
                ascent: units(face.ascender()),
                descent: units(face.descender()),
                cap_height: units(face.capital_height().unwrap_or(face.ascender())),
                italic_angle: face.italic_angle(),
            },
            glyphs: ('\u{20}'..='\u{2fff}').filter_map(glyph).collect(),
            remapper: GlyphRemapper::new(),
            used: BTreeMap::new(),
            data: data.to_vec(),
        })
    }

    /// Glifo do caractere, ou o de `?` se a fonte não o tiver.
    fn glyph(&self, c: char) -> Glyph {
        let c = if c.is_whitespace() || c.is_control() {
            ' '
        } else {
            c
        };
        let found = self.glyphs.get(&c).or_else(|| self.glyphs.get(&'?'));
        found.copied().unwrap_or(Glyph { id: 0, width: 0.0 })
    }

    fn use_glyph(&mut self, c: char) -> u16 {
        let glyph = self.glyph(c);
        let new = self.remapper.remap(glyph.id);
        self.used.entry(new).or_insert((c, glyph.width));
        new
    }

    fn write(
        self,
        pdf: &mut Pdf,
        next: &mut dyn FnMut() -> Ref,
        name: &[u8],
    ) -> Result<Ref, PdfError> {
        let subset = subsetter::subset(&self.data, 0, &self.remapper)
            .map_err(|e| PdfError::InvalidFont(e.to_string()))?;
        let [type0, cid, descriptor, cmap, file] = [(); 5].map(|()| next());
        let name = Name(name);

        pdf.type0_font(type0)
            .base_font(name)
            .encoding_predefined(Name(b"Identity-H"))
            .descendant_font(cid)
            .to_unicode(cmap);
        let mut font = pdf.cid_font(cid);
        font.subtype(CidFontType::Type2)
            .base_font(name)
            .system_info(IDENTITY)
            .font_descriptor(descriptor)
            .default_width(0.0)
            .cid_to_gid_map_predefined(Name(b"Identity"));
        let mut widths = font.widths();
        for (&id, &(_, width)) in &self.used {
            widths.same(id, id, width);
        }
        drop(widths);
        drop(font);

        let m = &self.metrics;
        let [x1, y1, x2, y2] = m.bbox;
        pdf.font_descriptor(descriptor)
            .name(name)
            .flags(FontFlags::NON_SYMBOLIC)
            .bbox(Rect::new(x1, y1, x2, y2))
            .italic_angle(m.italic_angle)
            .ascent(m.ascent)
            .descent(m.descent)
            .cap_height(m.cap_height)
            .stem_v(80.0)
            .font_file2(file);

        let mut to_unicode = UnicodeCmap::new(Name(b"Custom"), IDENTITY);
        for (&id, &(c, _)) in &self.used {
            to_unicode.pair(id, c);
        }
        pdf.cmap(cmap, to_unicode.finish().as_slice());

        let length = subset.len();
        let compressed = super::canvas::deflate(&subset);
        pdf.stream(file, &compressed)
            .filter(pdf_writer::Filter::FlateDecode)
            .pair(Name(b"Length1"), length as i32);
        Ok(type0)
    }
}
