//! DANFCE em bobina ou em folha A4.

use fiscal_core::newtypes::Cents;

use super::{fonts, new_canvas, status_lines};
use crate::engine::canvas::{Canvas, TextStyle};
use crate::engine::font::Font;
use crate::extract::nfe::{DanfeDoc, DanfeItem};
use crate::format::{self, money};
use crate::{DanfceOptions, DanfcePaper, PdfError};

/// Medidas de cada papel, em milímetros. As letras são em pontos.
struct Paper {
    width: f32,
    margin: f32,
    text: f32,
    qr_code: f32,
    /// Altura da folha. `None` é bobina, com a altura do conteúdo.
    height: Option<f32>,
}

impl Paper {
    fn new(paper: DanfcePaper) -> Self {
        match paper {
            DanfcePaper::Mm80 => Self {
                width: 80.0,
                margin: 4.0,
                text: 7.5,
                qr_code: 42.0,
                height: None,
            },
            DanfcePaper::Mm58 => Self {
                width: 58.0,
                margin: 5.0,
                text: 6.5,
                qr_code: 40.0,
                height: None,
            },
            DanfcePaper::A4 => Self {
                width: 210.0,
                margin: 15.0,
                text: 9.0,
                qr_code: 45.0,
                height: Some(297.0),
            },
        }
    }
}

/// Altura da página usada para medir a bobina.
const MEASURE: f32 = 100.0;

pub(crate) fn render(doc: &DanfeDoc, options: &DanfceOptions) -> Result<Vec<u8>, PdfError> {
    let paper = Paper::new(options.paper);
    let height = match paper.height {
        Some(height) => height,
        // Primeira passada: mede. A posição do conteúdo não depende da altura da página.
        None => draw(doc, options, &paper, MEASURE)?.1,
    };
    let (canvas, _) = draw(doc, options, &paper, height)?;
    canvas.finish(&format!("DANFE NFC-e {}", doc.access_key))
}

/// Desenha o documento e devolve também onde o conteúdo termina.
fn draw(
    doc: &DanfeDoc,
    options: &DanfceOptions,
    paper: &Paper,
    height: f32,
) -> Result<(Canvas, f32), PdfError> {
    let (canvas, logo) = new_canvas(fonts!(options), options.logo.as_deref())?;
    let mut receipt = Receipt {
        canvas,
        doc,
        options,
        x: paper.margin,
        y: 0.0,
        w: paper.width - 2.0 * paper.margin,
        text: TextStyle::new(paper.text),
        paper,
        height,
    };
    receipt.new_page();
    receipt.issuer(logo);
    receipt.notices();
    if options.items {
        receipt.items();
    }
    receipt.totals();
    receipt.consult()?;
    receipt.footer();
    Ok((receipt.canvas, receipt.y + paper.margin))
}

struct Receipt<'a> {
    canvas: Canvas,
    doc: &'a DanfeDoc,
    options: &'a DanfceOptions,
    paper: &'a Paper,
    height: f32,
    x: f32,
    y: f32,
    w: f32,
    text: TextStyle,
}

impl Receipt<'_> {
    fn new_page(&mut self) {
        self.canvas.add_page(self.paper.width, self.height);
        self.y = self.paper.margin;
    }

    /// Na folha A4, passa para outra página se o bloco não cabe. A bobina não tem quebra.
    fn reserve(&mut self, height: f32) {
        if self.paper.height.is_some() && self.y + height > self.height - self.paper.margin {
            self.new_page();
        }
    }

    fn lines(&mut self, text: &str, style: TextStyle) {
        for line in self.canvas.wrap(text, self.w, style) {
            self.reserve(style.line_height());
            self.canvas.draw_text(self.x, self.y, self.w, &line, style);
            self.y += style.line_height();
        }
    }

    /// Rótulo à esquerda e valor à direita, na mesma linha.
    fn pair(&mut self, label: &str, value: &str, style: TextStyle) {
        self.reserve(style.line_height());
        let used = self.canvas.text_width(style, value).min(self.w * 0.6);
        let label_width = self.w - used - 1.0;
        self.canvas
            .draw_text(self.x, self.y, label_width, label, style);
        let right = self.x + self.w - used;
        let value_style = style.right().shrink();
        self.canvas
            .draw_text(right, self.y, used, value, value_style);
        self.y += style.line_height();
    }

    fn separator(&mut self) {
        self.reserve(2.0);
        let y = self.y + 1.0;
        self.canvas
            .draw_line((self.x, y), (self.x + self.w, y), Some(0.8));
        self.y += 2.0;
    }

    fn issuer(&mut self, logo: Option<usize>) {
        if let Some(logo) = logo {
            let height = 18.0;
            self.canvas.draw_image(logo, self.x, self.y, self.w, height);
            self.y += height + 1.5;
        }
        let doc = self.doc;
        let e = &doc.issuer;
        let center = self.text.center();
        self.lines(&e.name, center.bold());
        let mut ids = format!("CNPJ: {}", format::tax_id(&e.tax_id));
        if !e.state_tax_id.is_empty() {
            ids.push_str(&format!("  IE: {}", e.state_tax_id));
        }
        self.lines(&ids, center);
        let city = format::join(&[&e.city, &e.state], "/");
        self.lines(
            &format::join(&[&e.address, &e.district, &city], ", "),
            center,
        );
        self.separator();
        self.lines(
            "Documento Auxiliar da Nota Fiscal de Consumidor Eletrônica",
            center.bold(),
        );
    }

    /// Avisos que o Manual manda pôr em destaque.
    fn notices(&mut self) {
        let doc = self.doc;
        let strong = TextStyle {
            size: self.text.size + 1.5,
            ..self.text
        }
        .bold()
        .center();
        if doc.contingency.is_some() {
            self.lines("EMITIDA EM CONTINGÊNCIA", strong);
            if doc.protocol.is_none() {
                self.lines("Pendente de autorização", self.text.center());
            }
        }
        for line in status_lines(doc, self.options.cancelled, None) {
            match line.as_str() {
                "CONTINGÊNCIA" => {}
                "SEM VALOR FISCAL" if doc.homologation => {
                    let text = "EMITIDA EM AMBIENTE DE HOMOLOGAÇÃO - SEM VALOR FISCAL";
                    self.lines(text, strong);
                }
                other => self.lines(other, strong),
            }
        }
    }

    fn items(&mut self) {
        self.separator();
        let bold = self.text.bold();
        self.pair("Código  Descrição", "", bold);
        self.pair("Qtde. UN x Vl. unit.", "Vl. total", bold);
        for item in &self.doc.items {
            self.item(item);
        }
    }

    fn item(&mut self, item: &DanfeItem) {
        let name = format::join(&[&item.code, &item.description], "  ");
        let lines = self.canvas.wrap(&name, self.w, self.text).len() + 1;
        self.reserve(lines as f32 * self.text.line_height());
        self.lines(&name, self.text);
        for note in &item.notes {
            self.lines(note, self.text.gray(0.3));
        }
        let quantity = format::decimal(&item.quantity, 0);
        let price = format::decimal(&item.unit_price, 2);
        let detail = format!("  {quantity} {} x {price}", item.unit);
        self.pair(&detail, &money(item.total), self.text);
        for (label, value) in [
            ("  Desconto", -item.discount.0),
            ("  Acréscimo", surcharge(item)),
        ] {
            if value != 0 {
                self.pair(label, &money(Cents(value)), self.text);
            }
        }
    }

    fn totals(&mut self) {
        let doc = self.doc;
        let t = &doc.totals;
        let of = |v: Option<Cents>| v.unwrap_or_default().0;
        let services = doc.issqn.as_ref().map_or(0, |i| of(i.v_serv));
        // Com vNFTot, o IBS, a CBS e o Imposto Seletivo entram por fora do vNF.
        let reform = t.v_nf.map_or(0, |v_nf| doc.total.0 - v_nf.0);
        let bold = self.text.bold();
        self.separator();
        self.pair(
            "Qtde. total de itens",
            &doc.items.len().to_string(),
            self.text,
        );
        self.pair(
            "Valor total R$",
            &money(Cents(of(t.v_prod) + services)),
            self.text,
        );
        for (label, value) in [
            ("Desconto R$", -of(t.v_desc)),
            (
                "Frete, seguro e outras R$",
                of(t.v_frete) + of(t.v_seg) + of(t.v_outro),
            ),
            (
                "ICMS ST e IPI R$",
                of(t.v_st) + of(t.v_fcp_st) + of(t.v_ipi),
            ),
            ("IBS, CBS e IS R$", reform),
        ] {
            if value != 0 {
                self.pair(label, &money(Cents(value)), self.text);
            }
        }
        let total = TextStyle {
            size: bold.size + 1.5,
            ..bold
        };
        self.pair("Valor a pagar R$", &money(doc.total), total);
        self.y += 0.8;
        self.pair("FORMA DE PAGAMENTO", "VALOR PAGO R$", bold);
        for payment in &doc.payments {
            self.pair(&payment.method, &money(payment.value), self.text);
        }
        if let Some(change) = doc.change.filter(|c| c.0 != 0) {
            self.pair("Troco R$", &money(change), self.text);
        }
    }

    fn consult(&mut self) -> Result<(), PdfError> {
        let doc = self.doc;
        let center = self.text.center();
        self.separator();
        if let Some(url) = &doc.consult_url {
            self.lines("Consulte pela chave de acesso em", center.bold());
            self.lines(url, center);
        }
        if !doc.access_key.is_empty() {
            let key = format::access_key(&doc.access_key);
            self.lines(&key, center.font(Font::Mono));
        }
        if let Some(data) = &doc.qr_code {
            let size = self.paper.qr_code;
            self.reserve(size);
            let x = self.x + (self.w - size) / 2.0;
            self.canvas.draw_qrcode(x, self.y, size, data)?;
            self.y += size;
        }
        Ok(())
    }

    fn footer(&mut self) {
        let doc = self.doc;
        let center = self.text.center();
        match &doc.recipient {
            Some(d) => {
                let id = match d.tax_id.len() {
                    0 => String::new(),
                    11 => format!("CPF {}", format::tax_id(&d.tax_id)),
                    14 => format!("CNPJ {}", format::tax_id(&d.tax_id)),
                    _ => format!("Id. estrangeiro {}", d.tax_id),
                };
                let consumer = format::join(&["CONSUMIDOR", &id], " - ");
                self.lines(&consumer, center.bold());
                self.lines(&d.name, center);
                let city = format::join(&[&d.city, &d.state], "/");
                self.lines(
                    &format::join(&[&d.address, &d.district, &city], ", "),
                    center,
                );
            }
            None => self.lines("CONSUMIDOR NÃO IDENTIFICADO", center.bold()),
        }
        let number = format::document_number(doc.number);
        let issued = doc.issued_at.map(format::date_time).unwrap_or_default();
        let copy = self.options.copy_label.clone().unwrap_or_default();
        let id = format!("NFC-e nº {number} Série {:03} {issued}", doc.series);
        self.lines(&format::join(&[&id, &copy], " - "), center.bold());
        if let Some(p) = &doc.protocol {
            self.lines(&format!("Protocolo de autorização: {}", p.number), center);
            let at = format::date_time(p.at);
            self.lines(&format!("Data de autorização: {at}"), center);
        }
        self.taxes();
        if !doc.additional_info.is_empty() {
            self.separator();
            for line in &doc.additional_info {
                self.lines(line, self.text);
            }
        }
    }

    /// IBS, CBS e Imposto Seletivo destacados na nota.
    fn taxes(&mut self) {
        let Some(r) = &self.doc.reform_totals else {
            return;
        };
        let sum = |a: Option<Cents>, b: Option<Cents>| match (a, b) {
            (None, None) => None,
            _ => Some(Cents(a.unwrap_or_default().0 + b.unwrap_or_default().0)),
        };
        let taxes = [
            ("CBS", sum(r.v_cbs, r.v_cbs_mono)),
            ("IBS UF", r.v_ibs_uf),
            ("IBS município", r.v_ibs_mun),
            ("IBS monofásico", r.v_ibs_mono),
            ("Imposto Seletivo", r.v_is),
        ];
        self.separator();
        for (label, value) in taxes {
            if let Some(value) = value.filter(|v| v.0 != 0) {
                self.pair(&format!("{label} R$"), &money(value), self.text);
            }
        }
    }
}

fn surcharge(item: &DanfeItem) -> i64 {
    item.freight.0 + item.insurance.0 + item.other.0
}
