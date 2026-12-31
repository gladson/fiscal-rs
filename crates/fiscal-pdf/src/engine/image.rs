//! Logo do emitente: JPEG sem recodificar e, com a feature `png`, PNG.

use pdf_writer::{Filter, Name, Pdf, Ref};

use crate::PdfError;

/// Imagem pronta para virar um objeto do PDF.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Image {
    pub(crate) width: u16,
    pub(crate) height: u16,
    color: Color,
    filter: Filter,
    data: Vec<u8>,
    /// Transparência, com um byte por ponto, já comprimida.
    alpha: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Color {
    Gray,
    Rgb,
    /// O Photoshop grava o CMYK invertido.
    Cmyk {
        inverted: bool,
    },
}

fn invalid(motivo: impl Into<String>) -> PdfError {
    PdfError::InvalidImage(motivo.into())
}

impl Image {
    pub(crate) fn parse(data: &[u8]) -> Result<Self, PdfError> {
        if data.starts_with(&[0xff, 0xd8]) {
            jpeg(data)
        } else if data.starts_with(b"\x89PNG") {
            png(data)
        } else {
            Err(invalid("use uma imagem JPEG ou PNG"))
        }
    }

    pub(crate) fn write(&self, pdf: &mut Pdf, id: Ref, next: &mut dyn FnMut() -> Ref) {
        let mask = self.alpha.as_ref().map(|alpha| (next(), alpha));
        let mut image = pdf.image_xobject(id, &self.data);
        image.filter(self.filter);
        image.width(i32::from(self.width));
        image.height(i32::from(self.height));
        image.color_space_name(Name(match self.color {
            Color::Gray => b"DeviceGray",
            Color::Rgb => b"DeviceRGB",
            Color::Cmyk { .. } => b"DeviceCMYK",
        }));
        image.bits_per_component(8);
        if self.color == (Color::Cmyk { inverted: true }) {
            image.decode([1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0]);
        }
        if let Some((mask_id, _)) = mask {
            image.s_mask(mask_id);
        }
        drop(image);
        if let Some((mask_id, alpha)) = mask {
            let mut image = pdf.image_xobject(mask_id, alpha);
            image.filter(Filter::FlateDecode);
            image.width(i32::from(self.width));
            image.height(i32::from(self.height));
            image.color_space_name(Name(b"DeviceGray"));
            image.bits_per_component(8);
        }
    }
}

/// Lê as dimensões e as cores no cabeçalho SOF. Os dados vão para o PDF como estão.
fn jpeg(data: &[u8]) -> Result<Image, PdfError> {
    let truncated = || invalid("JPEG incompleto");
    let mut adobe = false;
    let mut i = 2;
    loop {
        let &[0xff, marker] = data.get(i..i + 2).ok_or_else(truncated)? else {
            return Err(invalid("JPEG corrompido"));
        };
        match marker {
            // Preenchimento e marcadores sem conteúdo.
            0xff => {
                i += 1;
                continue;
            }
            0x01 | 0xd0..=0xd7 => {
                i += 2;
                continue;
            }
            _ => {}
        }
        let length = data.get(i + 2..i + 4).ok_or_else(truncated)?;
        let length = usize::from(u16::from_be_bytes([length[0], length[1]]));
        let segment = data.get(i + 4..i + 2 + length).ok_or_else(truncated)?;
        match marker {
            0xee => adobe |= segment.starts_with(b"Adobe"),
            // SOF0 a SOF2: os que o PDF aceita.
            0xc0..=0xc2 => return jpeg_frame(data, segment, adobe),
            0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => {
                return Err(invalid("tipo de JPEG não aceito no PDF"));
            }
            0xd9 | 0xda => return Err(invalid("JPEG sem dimensões")),
            _ => {}
        }
        i += 2 + length;
    }
}

fn jpeg_frame(data: &[u8], segment: &[u8], adobe: bool) -> Result<Image, PdfError> {
    let &[bits, h1, h2, w1, w2, components, ..] = segment else {
        return Err(invalid("JPEG incompleto"));
    };
    let (width, height) = (u16::from_be_bytes([w1, w2]), u16::from_be_bytes([h1, h2]));
    if bits != 8 || width == 0 || height == 0 {
        return Err(invalid("JPEG com dimensões ou profundidade não aceitas"));
    }
    let color = match components {
        1 => Color::Gray,
        3 => Color::Rgb,
        4 => Color::Cmyk { inverted: adobe },
        _ => return Err(invalid("JPEG com número de cores não aceito")),
    };
    Ok(Image {
        width,
        height,
        color,
        filter: Filter::DctDecode,
        data: data.to_vec(),
        alpha: None,
    })
}

#[cfg(not(feature = "png"))]
fn png(_: &[u8]) -> Result<Image, PdfError> {
    Err(invalid("para usar PNG, ative a feature `png`"))
}

#[cfg(feature = "png")]
fn png(data: &[u8]) -> Result<Image, PdfError> {
    use super::canvas::deflate;

    /// Limite de pontos, para um arquivo pequeno não esgotar a memória.
    const MAX_PIXELS: u32 = 16_000_000;

    let error = |e: png::DecodingError| invalid(e.to_string());
    let mut decoder = png::Decoder::new(std::io::Cursor::new(data));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(error)?;
    let (width, height) = reader.info().size();
    if width.checked_mul(height).is_none_or(|n| n > MAX_PIXELS) {
        return Err(invalid("PNG com mais de 16 milhões de pontos"));
    }
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| invalid("PNG grande demais"))?;
    let mut pixels = vec![0; size];
    let frame = reader.next_frame(&mut pixels).map_err(error)?;
    pixels.truncate(frame.buffer_size());

    let (color, channels, has_alpha) = match frame.color_type {
        png::ColorType::Grayscale => (Color::Gray, 1, false),
        png::ColorType::GrayscaleAlpha => (Color::Gray, 1, true),
        png::ColorType::Rgb => (Color::Rgb, 3, false),
        png::ColorType::Rgba => (Color::Rgb, 3, true),
        png::ColorType::Indexed => return Err(invalid("PNG indexado não convertido")),
    };
    let dimension = |v: u32| u16::try_from(v).map_err(|_| invalid("PNG grande demais"));
    let (samples, alpha) = if has_alpha {
        let points = pixels.chunks_exact(channels + 1);
        let samples: Vec<u8> = points
            .clone()
            .flat_map(|p| &p[..channels])
            .copied()
            .collect();
        let alpha: Vec<u8> = points.map(|p| p[channels]).collect();
        (samples, Some(deflate(&alpha)))
    } else {
        (pixels, None)
    };
    Ok(Image {
        width: dimension(width)?,
        height: dimension(height)?,
        color,
        filter: Filter::FlateDecode,
        data: deflate(&samples),
        alpha,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cabeçalho de JPEG com APP0, um byte de preenchimento e o SOF pedido.
    fn jpeg_com(sof: u8, componentes: u8, adobe: bool) -> Vec<u8> {
        let mut data = vec![0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 1];
        if adobe {
            data.extend([0xff, 0xee, 0, 7]);
            data.extend(b"Adobe");
        }
        data.extend([0xff, 0xff, sof, 0, 8, 8, 0, 20, 1, 44, componentes]);
        data
    }

    #[test]
    fn le_o_cabecalho_do_jpeg() {
        let image = Image::parse(&jpeg_com(0xc0, 3, false)).unwrap();
        assert_eq!((image.width, image.height), (300, 20));
        assert_eq!(image.color, Color::Rgb);
        assert_eq!(image.filter, Filter::DctDecode);
        let image = Image::parse(&jpeg_com(0xc2, 1, false)).unwrap();
        assert_eq!(image.color, Color::Gray);
        let image = Image::parse(&jpeg_com(0xc0, 4, true)).unwrap();
        assert_eq!(image.color, Color::Cmyk { inverted: true });
    }

    #[test]
    fn recusa_imagem_que_o_pdf_nao_aceita() {
        let completo = jpeg_com(0xc0, 3, false);
        for data in [
            &b"GIF89a"[..],
            &[],
            &[0xff, 0xd8],
            &completo[..completo.len() - 4],
            &jpeg_com(0xc3, 3, false),
            &jpeg_com(0xc0, 2, false),
            &jpeg_com(0xda, 3, false),
            &[0xff, 0xd8, 0xff, 0xe0, 0, 0],
            b"\x89PNG\r\n\x1a\n",
        ] {
            let result = Image::parse(data);
            assert!(matches!(result, Err(PdfError::InvalidImage(_))), "{data:?}");
        }
    }

    #[cfg(feature = "png")]
    #[test]
    fn separa_a_transparencia_do_png() {
        let mut data = Vec::new();
        let mut encoder = png::Encoder::new(&mut data, 2, 1);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&[255, 0, 0, 255, 0, 0, 255, 128])
            .unwrap();
        writer.finish().unwrap();

        let image = Image::parse(&data).unwrap();
        assert_eq!((image.width, image.height), (2, 1));
        assert_eq!(image.color, Color::Rgb);
        assert_eq!(
            image.data,
            super::super::canvas::deflate(&[255, 0, 0, 0, 0, 255])
        );
        assert_eq!(
            image.alpha,
            Some(super::super::canvas::deflate(&[255, 128]))
        );
    }
}
