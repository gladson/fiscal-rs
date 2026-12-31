//! Páginas em milímetros, com a origem no canto superior esquerdo.

use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use pdf_writer::{Content, Filter, Name, Pdf, Rect, Ref, Str, TextStr};

use super::font::{Font, Fonts};
use super::image::Image;
use super::{barcode, qrcode};
use crate::PdfError;

/// Pontos por milímetro.
const PT: f32 = 72.0 / 25.4;
/// Altura do traço das maiúsculas da Helvetica, em relação ao corpo.
const CAP_HEIGHT: f32 = 0.718;
/// Altura da linha, em relação ao corpo.
const LEADING: f32 = 1.15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Align {
    Left,
    Center,
    Right,
}

/// Traço dos quadros, em pontos.
const THIN: f32 = 0.5;

/// O que fazer com o texto de uma linha que não cabe na largura.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Overflow {
    /// Corta e termina em reticências.
    Truncate,
    /// Diminui a letra. É o certo para valores, que não podem perder dígitos.
    Shrink,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TextStyle {
    pub(crate) font: Font,
    /// Corpo da fonte, em pontos.
    pub(crate) size: f32,
    pub(crate) align: Align,
    pub(crate) overflow: Overflow,
    /// 0 é preto e 1, branco.
    pub(crate) gray: f32,
    /// Em vermelho, para avisos.
    pub(crate) red: bool,
}

impl TextStyle {
    pub(crate) const fn new(size: f32) -> Self {
        Self {
            font: Font::Regular,
            size,
            align: Align::Left,
            overflow: Overflow::Truncate,
            gray: 0.0,
            red: false,
        }
    }

    pub(crate) const fn bold(self) -> Self {
        self.font(Font::Bold)
    }

    pub(crate) const fn font(mut self, font: Font) -> Self {
        self.font = font;
        self
    }

    pub(crate) const fn center(mut self) -> Self {
        self.align = Align::Center;
        self
    }

    pub(crate) const fn right(mut self) -> Self {
        self.align = Align::Right;
        self
    }

    pub(crate) const fn shrink(mut self) -> Self {
        self.overflow = Overflow::Shrink;
        self
    }

    pub(crate) const fn red(mut self) -> Self {
        self.red = true;
        self
    }

    pub(crate) const fn gray(mut self, gray: f32) -> Self {
        self.gray = gray;
        self
    }

    /// Altura de uma linha, em milímetros.
    pub(crate) fn line_height(self) -> f32 {
        self.size * LEADING / PT
    }
}

struct Page {
    width: f32,
    height: f32,
    content: Content,
}

/// Documento em construção. O desenho vai sempre para a última página.
pub(crate) struct Canvas {
    pages: Vec<Page>,
    fonts: Fonts,
    images: Vec<Image>,
}

impl Canvas {
    pub(crate) fn new(fonts: Fonts) -> Self {
        Self {
            pages: Vec::new(),
            fonts,
            images: Vec::new(),
        }
    }

    pub(crate) fn add_page(&mut self, width: f32, height: f32) {
        self.pages.push(Page {
            width,
            height,
            content: Content::new(),
        });
    }

    pub(crate) fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// Conteúdo e altura da página atual.
    fn page(&mut self) -> (&mut Content, f32) {
        if self.pages.is_empty() {
            self.add_page(210.0, 297.0);
        }
        let page = self.pages.last_mut().expect("há ao menos uma página");
        (&mut page.content, page.height)
    }

    pub(crate) fn add_image(&mut self, image: Image) -> usize {
        self.images.push(image);
        self.images.len() - 1
    }

    pub(crate) fn draw_line(&mut self, from: (f32, f32), to: (f32, f32), dash: Option<f32>) {
        let (content, height) = self.page();
        content.save_state().set_line_width(THIN);
        if let Some(dash) = dash {
            content.set_dash_pattern([dash * PT, dash * PT], 0.0);
        }
        content
            .move_to(from.0 * PT, (height - from.1) * PT)
            .line_to(to.0 * PT, (height - to.1) * PT)
            .stroke()
            .restore_state();
    }

    pub(crate) fn draw_rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let (content, height) = self.page();
        content
            .set_line_width(THIN)
            .rect(x * PT, (height - y - h) * PT, w * PT, h * PT)
            .stroke();
    }

    /// Borda da página, com 1 ponto.
    pub(crate) fn draw_border(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let (content, height) = self.page();
        content
            .save_state()
            .set_line_width(1.0)
            .rect(x * PT, (height - y - h) * PT, w * PT, h * PT)
            .stroke()
            .restore_state();
    }

    pub(crate) fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, gray: f32) {
        let (content, height) = self.page();
        content
            .save_state()
            .set_fill_gray(gray)
            .rect(x * PT, (height - y - h) * PT, w * PT, h * PT)
            .fill_nonzero()
            .restore_state();
    }

    /// Largura do texto, em milímetros.
    pub(crate) fn text_width(&self, style: TextStyle, text: &str) -> f32 {
        self.fonts.width(style.font, text) * style.size / 1000.0 / PT
    }

    /// Escreve uma linha com o topo em `y`, dentro da largura `w`.
    pub(crate) fn draw_text(&mut self, x: f32, y: f32, w: f32, text: &str, style: TextStyle) {
        let (text, style, width) = self.fit(text, w, style);
        if text.is_empty() {
            return;
        }
        let x = match style.align {
            Align::Left => x,
            Align::Center => x + (w - width) / 2.0,
            Align::Right => x + w - width,
        };
        let leading = (LEADING - CAP_HEIGHT) / 2.0 * style.size / PT;
        let baseline = y + leading + CAP_HEIGHT * style.size / PT;
        self.show([1.0, 0.0, 0.0, 1.0], x, baseline, &text, style);
    }

    /// Escreve uma linha de baixo para cima, com o pé das letras em `x` e o início em `y`.
    pub(crate) fn draw_vertical_text(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        text: &str,
        style: TextStyle,
    ) {
        let (text, style, width) = self.fit(text, w, style);
        let y = match style.align {
            Align::Left => y,
            Align::Center => y - (w - width) / 2.0,
            Align::Right => y - (w - width),
        };
        self.show([0.0, 1.0, -1.0, 0.0], x, y, &text, style);
    }

    /// Escreve um texto grande na diagonal da página, no tom `gray`.
    pub(crate) fn draw_watermark(&mut self, lines: &[String], gray: f32) {
        let (_, height) = self.page();
        let width = self.pages.last().map_or(0.0, |p| p.width);
        let diagonal = width.hypot(height);
        let (sin, cos) = (height / diagonal, width / diagonal);
        let style = lines
            .iter()
            .fold(TextStyle::new(64.0).bold(), |style, line| {
                let limit = diagonal * 0.75 / self.text_width(style, line);
                TextStyle {
                    size: style.size * limit.min(1.0),
                    ..style
                }
            });
        let style = style.gray(gray);
        let step = style.size * LEADING / PT;
        for (i, line) in lines.iter().enumerate() {
            let half = self.text_width(style, line) / 2.0;
            // Distância do centro da página, na perpendicular ao texto.
            let offset = (i as f32 - (lines.len() as f32 - 1.0) / 2.0) * step + step * 0.3;
            let x = width / 2.0 - half * cos + offset * sin;
            let y = height / 2.0 + half * sin + offset * cos;
            self.show([cos, sin, -sin, cos], x, y, line, style);
        }
    }

    fn show(&mut self, rotation: [f32; 4], x: f32, y: f32, text: &str, style: TextStyle) {
        let encoded = self.fonts.encode(style.font, text);
        let (content, height) = self.page();
        let [a, b, c, d] = rotation;
        content.save_state();
        if style.red {
            content.set_fill_rgb(1.0, 0.0, 0.0);
        } else {
            content.set_fill_gray(style.gray);
        }
        content
            .begin_text()
            .set_font(style.font.resource(), style.size)
            .set_text_matrix([a, b, c, d, x * PT, (height - y) * PT])
            .show(Str(&encoded))
            .end_text()
            .restore_state();
    }

    /// Ajusta o texto à largura e devolve também a largura final.
    fn fit(&self, text: &str, w: f32, style: TextStyle) -> (String, TextStyle, f32) {
        let text = text.trim();
        let width = self.text_width(style, text);
        // A folga evita cortar por erro de arredondamento.
        if width <= w + 0.01 {
            return (text.to_owned(), style, width);
        }
        if style.overflow == Overflow::Shrink {
            let size = style.size * w / width;
            return (text.to_owned(), TextStyle { size, ..style }, w);
        }
        let mut cut = text.to_owned();
        while cut.pop().is_some() {
            let candidate = format!("{}…", cut.trim_end());
            let width = self.text_width(style, &candidate);
            if width <= w {
                return (candidate, style, width);
            }
        }
        (String::new(), style, 0.0)
    }

    /// Quebra o texto em linhas que cabem na largura. Respeita as quebras do texto e
    /// parte a palavra que sozinha passa da linha.
    pub(crate) fn wrap(&self, text: &str, w: f32, style: TextStyle) -> Vec<String> {
        let fits = |line: &str| self.text_width(style, line) <= w + 0.01;
        let mut lines = Vec::new();
        for paragraph in text.lines() {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                let candidate = match line.as_str() {
                    "" => word.to_owned(),
                    _ => format!("{line} {word}"),
                };
                if fits(&candidate) {
                    line = candidate;
                    continue;
                }
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                for c in word.chars() {
                    line.push(c);
                    if !fits(&line) && line.chars().count() > 1 {
                        line.pop();
                        lines.push(std::mem::replace(&mut line, c.to_string()));
                    }
                }
            }
            if !line.is_empty() {
                lines.push(line);
            }
        }
        lines
    }

    /// Escreve as linhas uma abaixo da outra e devolve a posição após a última.
    pub(crate) fn draw_lines(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        lines: &[impl AsRef<str>],
        style: TextStyle,
    ) -> f32 {
        let step = style.line_height();
        (0..).zip(lines).for_each(|(i, line): (u16, _)| {
            self.draw_text(x, y + f32::from(i) * step, w, line.as_ref(), style);
        });
        y + lines.len() as f32 * step
    }

    /// Desenha a imagem centralizada, no maior tamanho que cabe na área.
    pub(crate) fn draw_image(&mut self, image: usize, x: f32, y: f32, w: f32, h: f32) {
        let Some(size) = self.images.get(image) else {
            return;
        };
        let (iw, ih) = (f32::from(size.width), f32::from(size.height));
        let scale = (w / iw).min(h / ih);
        let (iw, ih) = (iw * scale, ih * scale);
        let (x, y) = (x + (w - iw) / 2.0, y + (h - ih) / 2.0);
        let (content, height) = self.page();
        content
            .save_state()
            .transform([iw * PT, 0.0, 0.0, ih * PT, x * PT, (height - y - ih) * PT])
            .x_object(Name(image_name(image).as_bytes()))
            .restore_state();
    }

    /// Desenha um Code 128 que ocupa toda a largura, com as margens claras incluídas.
    pub(crate) fn draw_barcode_128c(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        text: &str,
    ) -> Result<(), PdfError> {
        let widths = barcode::code128(text)?;
        let total = widths.iter().sum::<u16>() + 2 * barcode::QUIET_ZONE;
        let module = w / f32::from(total);
        let mut position = barcode::QUIET_ZONE;
        let (content, height) = self.page();
        for (i, width) in widths.into_iter().enumerate() {
            if i % 2 == 0 {
                let bar = f32::from(width) * module;
                let left = x + f32::from(position) * module;
                content.rect(left * PT, (height - y - h) * PT, bar * PT, h * PT);
            }
            position += width;
        }
        content.fill_nonzero();
        Ok(())
    }

    /// Desenha um QR Code no quadrado, com a margem clara incluída.
    pub(crate) fn draw_qrcode(
        &mut self,
        x: f32,
        y: f32,
        size: f32,
        data: &str,
    ) -> Result<(), PdfError> {
        let (side, runs) = qrcode::qr_runs(data)?;
        let module = size / (side + 2 * qrcode::QUIET_ZONE) as f32;
        let at = |modules: usize| (modules + qrcode::QUIET_ZONE) as f32 * module;
        let (content, height) = self.page();
        for run in runs {
            let bottom = y + at(run.y) + module;
            let width = run.len as f32 * module;
            content.rect(
                (x + at(run.x)) * PT,
                (height - bottom) * PT,
                width * PT,
                module * PT,
            );
        }
        content.fill_nonzero();
        Ok(())
    }

    /// Gera o arquivo PDF.
    pub(crate) fn finish(mut self, title: &str) -> Result<Vec<u8>, PdfError> {
        self.page();
        let mut last = 0;
        let mut next = || {
            last += 1;
            Ref::new(last)
        };
        let [catalog, tree, info] = [(); 3].map(|()| next());

        let mut pdf = Pdf::new();
        pdf.catalog(catalog).pages(tree).lang(TextStr("pt-BR"));
        pdf.document_info(info)
            .title(TextStr(title))
            .producer(TextStr("fiscalbr-pdf"));
        let fonts = self.fonts.write(&mut pdf, &mut next)?;
        let images: Vec<Ref> = self.images.iter().map(|_| next()).collect();
        for (image, &id) in self.images.iter().zip(&images) {
            image.write(&mut pdf, id, &mut next);
        }

        let pages: Vec<(Page, Ref, Ref)> = self
            .pages
            .into_iter()
            .map(|p| (p, next(), next()))
            .collect();
        pdf.pages(tree)
            .kids(pages.iter().map(|(_, id, _)| *id))
            .count(pages.len() as i32);
        for (page, id, content) in pages {
            let mut object = pdf.page(id);
            object
                .parent(tree)
                .media_box(Rect::new(0.0, 0.0, page.width * PT, page.height * PT))
                .contents(content);
            let mut resources = object.resources();
            resources
                .fonts()
                .pairs(fonts.iter().map(|&(font, id)| (font.resource(), id)));
            let mut x_objects = resources.x_objects();
            for (i, &id) in images.iter().enumerate() {
                x_objects.pair(Name(image_name(i).as_bytes()), id);
            }
            drop(x_objects);
            drop(resources);
            drop(object);
            let data = deflate(page.content.finish().as_slice());
            pdf.stream(content, &data).filter(Filter::FlateDecode);
        }
        Ok(pdf.finish())
    }
}

fn image_name(index: usize) -> String {
    format!("Im{index}")
}

/// Comprime para `/FlateDecode`.
pub(crate) fn deflate(data: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(data)
        .and_then(|()| encoder.finish())
        .expect("escrever em memória não falha")
}

#[cfg(test)]
mod tests {
    use super::*;

    const STYLE: TextStyle = TextStyle::new(8.0);

    #[test]
    fn quebra_por_palavra_e_parte_a_que_nao_cabe() {
        let canvas = Canvas::new(Fonts::default());
        let width = canvas.text_width(STYLE, "aaaa bbbb");
        assert_eq!(
            canvas.wrap("aaaa bbbb cc\n\ndd", width, STYLE),
            ["aaaa bbbb", "cc", "dd"]
        );
        let width = canvas.text_width(STYLE, "0000");
        assert_eq!(
            canvas.wrap("1234567890", width, STYLE),
            ["1234", "5678", "90"]
        );
        assert!(canvas.wrap(" \n ", width, STYLE).is_empty());
        // Largura menor que uma letra: uma por linha, sem laço infinito.
        assert_eq!(canvas.wrap("abc", 0.1, STYLE), ["a", "b", "c"]);
    }

    #[test]
    fn valor_diminui_e_texto_e_cortado() {
        let canvas = Canvas::new(Fonts::default());
        let (text, style, width) = canvas.fit("1.234.567,89", 5.0, STYLE.shrink());
        assert_eq!(text, "1.234.567,89");
        assert!(style.size < 8.0 && width <= 5.0);
        let (text, style, width) = canvas.fit("Razão social muito comprida", 20.0, STYLE);
        assert!(text.ends_with('…') && style.size == 8.0 && width <= 20.0);
        let (text, ..) = canvas.fit("abc", 0.1, STYLE);
        assert_eq!(text, "");
    }

    #[test]
    fn origem_no_topo_e_unidade_em_milimetros() {
        let mut canvas = Canvas::new(Fonts::default());
        canvas.add_page(210.0, 297.0);
        canvas.draw_rect(0.0, 0.0, 25.4, 25.4);
        let content = canvas.pages.pop().unwrap().content.finish();
        let text = String::from_utf8(content.as_slice().to_vec()).unwrap();
        let line = text.lines().find(|l| l.ends_with(" re")).unwrap();
        let numbers: Vec<f32> = line
            .split(' ')
            .take(4)
            .map(|n| n.parse().unwrap())
            .collect();
        // 297 mm são 841,89 pt; a base do quadrado de uma polegada fica 72 pt abaixo.
        for (found, expected) in numbers.iter().zip([0.0, 769.89, 72.0, 72.0]) {
            assert!((found - expected).abs() < 0.01, "{line}");
        }
    }
}
