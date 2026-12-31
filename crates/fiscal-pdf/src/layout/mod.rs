//! Leiautes dos documentos.

pub(crate) mod damdfe;
pub(crate) mod danfce;
pub(crate) mod danfe;
pub(crate) mod danfse;
mod sheet;
mod table;

use crate::PdfError;
use crate::engine::canvas::Canvas;
use crate::engine::font::Fonts;
use crate::engine::image::Image;
use crate::extract::nfe::DanfeDoc;

/// Fontes do documento: as informadas, com a feature `embed-fonts`, ou as padrão.
macro_rules! fonts {
    ($options:expr) => {{
        #[cfg(feature = "embed-fonts")]
        let fonts = $crate::layout::embedded_fonts($options.fonts.as_ref())?;
        #[cfg(not(feature = "embed-fonts"))]
        let fonts = $crate::engine::font::Fonts::default();
        fonts
    }};
}
pub(crate) use fonts;

#[cfg(feature = "embed-fonts")]
pub(crate) fn embedded_fonts(fonts: Option<&crate::EmbeddedFonts>) -> Result<Fonts, PdfError> {
    let embedded = fonts
        .map(crate::engine::embedded::Embedded::new)
        .transpose()?;
    Ok(Fonts { embedded })
}

/// Cria o documento com o logo já carregado.
fn new_canvas(fonts: Fonts, logo: Option<&[u8]>) -> Result<(Canvas, Option<usize>), PdfError> {
    let mut canvas = Canvas::new(fonts);
    let logo = logo.map(Image::parse).transpose()?;
    let logo = logo.map(|image| canvas.add_image(image));
    Ok((canvas, logo))
}

/// Situações da nota que não podem passar despercebidas no papel.
fn status_lines(doc: &DanfeDoc, cancelled: bool, extra: Option<&String>) -> Vec<String> {
    let mut lines: Vec<String> = extra.cloned().into_iter().collect();
    if cancelled || doc.cancelled {
        lines.push("CANCELADA".into());
    }
    if doc.protocol.as_ref().is_some_and(|p| p.denied) {
        lines.push("USO DENEGADO".into());
    }
    if doc.contingency.is_some() && doc.protocol.is_none() {
        lines.push("CONTINGÊNCIA".into());
    }
    if doc.homologation || (doc.protocol.is_none() && doc.contingency.is_none()) {
        lines.push("SEM VALOR FISCAL".into());
    }
    lines
}
