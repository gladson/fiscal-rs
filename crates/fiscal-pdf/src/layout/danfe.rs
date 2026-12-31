//! DANFE em folha A4.

use fiscal_core::FiscalDate;
use fiscal_core::newtypes::Cents;
use fiscal_core::types::{EmissionType, TaxRegime};

use super::sheet::{Cell, LABEL, PAD, Sheet, VALUE, cell};
use super::table::{CellLines, Column, Line, Table, column, min_height, wrap_row};
use super::{fonts, new_canvas, status_lines};
use crate::engine::canvas::Align::{Center, Left, Right};
use crate::engine::canvas::{Canvas, TextStyle};
use crate::extract::nfe::{DanfeDoc, DanfeItem, DanfeParty, DanfeTax, DanfeTaxKind};
use crate::format::{self, money};
use crate::{DanfeLayout, DanfeOptions, Orientation, PdfError};

const MARGIN: f32 = 5.0;
const HEADER_HEIGHT: f32 = 32.0;
/// Canhoto, com a linha de corte.
const STUB: f32 = 20.0;
/// Duplicatas impressas no quadro. As outras vão para as informações complementares.
const MAX_INSTALLMENTS: usize = 18;
const INFO: TextStyle = TextStyle::new(6.0);

/// Colunas do Manual de Orientação do Contribuinte.
const CLASSIC: [Column; 14] = [
    column("CÓDIGO\nPRODUTO", 15.0, Left),
    column("DESCRIÇÃO DO PRODUTO / SERVIÇO", 50.0, Left),
    column("NCM/SH", 12.0, Center),
    column("O/CST", 8.0, Center),
    column("CFOP", 7.0, Center),
    column("UN", 7.0, Center),
    column("QUANT.", 13.0, Right),
    column("VALOR\nUNIT.", 14.0, Right),
    column("VALOR\nTOTAL", 14.0, Right),
    column("B. CÁLC.\nICMS", 14.0, Right),
    column("VALOR\nICMS", 13.0, Right),
    column("VALOR\nIPI", 12.0, Right),
    column("ALÍQ.\nICMS", 8.0, Right),
    column("ALÍQ.\nIPI", 8.0, Right),
];

/// Colunas da NT 2026.010.
const RTC: [Column; 8] = [
    column("DESCRIÇÃO DO PRODUTO / SERVIÇO", 42.0, Left),
    column("CST /\nCFOP", 13.0, Left),
    column("QTD / UN", 15.0, Center),
    column("VLR UNIT", 16.0, Right),
    column("VLR TOTAL", 16.0, Right),
    column("BASES DE CÁLCULO", 27.0, Left),
    column("ALÍQUOTAS", 31.0, Left),
    column("VALOR DOS TRIBUTOS", 40.0, Left),
];

/// Resolve [`DanfeLayout::Auto`].
pub(crate) fn uses_rtc(doc: &DanfeDoc, options: &DanfeOptions) -> bool {
    match options.layout {
        DanfeLayout::Classic => false,
        DanfeLayout::Rtc => true,
        DanfeLayout::Auto => {
            let start = FiscalDate::new(2026, 12, 1).ok();
            let issued = doc.issued_at.map(|at| at.date());
            doc.has_reform_taxes() || issued.is_some_and(|date| Some(date) >= start)
        }
    }
}

pub(crate) fn render(doc: &DanfeDoc, options: &DanfeOptions) -> Result<Vec<u8>, PdfError> {
    // A folha traz o total de páginas, que só se sabe depois de desenhar todas.
    let pages = draw(doc, options, 0)?.page_count();
    draw(doc, options, pages)?.finish(&format!("DANFE {}", doc.access_key))
}

fn draw(doc: &DanfeDoc, options: &DanfeOptions, pages: usize) -> Result<Canvas, PdfError> {
    let (canvas, logo) = new_canvas(fonts!(options), options.logo.as_deref())?;
    let landscape = match options.orientation {
        Some(orientation) => orientation == Orientation::Landscape,
        None => doc.landscape,
    };
    let rtc = uses_rtc(doc, options);
    let mut danfe = Danfe {
        sheet: Sheet {
            canvas,
            x: 0.0,
            y: 0.0,
            w: 0.0,
            bottom: 0.0,
        },
        doc,
        options,
        logo,
        landscape,
        rtc,
        pages,
    };
    danfe.draw()?;
    Ok(danfe.sheet.canvas)
}

struct Danfe<'a> {
    sheet: Sheet,
    doc: &'a DanfeDoc,
    options: &'a DanfeOptions,
    logo: Option<usize>,
    landscape: bool,
    rtc: bool,
    /// Total de páginas, ou zero na primeira passada.
    pages: usize,
}

impl Danfe<'_> {
    fn draw(&mut self) -> Result<(), PdfError> {
        self.start_page()?;
        self.recipient();
        let extra_installments = self.billing();
        if self.rtc {
            self.rtc_totals();
        } else {
            self.classic_totals();
        }
        self.issqn();
        self.transport();

        let info = self.info_lines(extra_installments);
        let block = self.info_block_height(&info);
        let items_bottom = self.sheet.bottom - block;
        let mut next = self.items_first_page(items_bottom);
        self.sheet.y = items_bottom;
        let mut rest = self.info_block(&info, block)?;
        while next.is_some() || !rest.is_empty() {
            self.start_page()?;
            if let Some(from) = next.take() {
                let bottom = self.sheet.bottom;
                next = self.items(from, bottom, false);
            }
            if next.is_none() && !rest.is_empty() {
                rest = self.info_continuation(rest);
            }
        }
        Ok(())
    }

    fn start_page(&mut self) -> Result<(), PdfError> {
        let (width, height) = if self.landscape {
            (297.0, 210.0)
        } else {
            (210.0, 297.0)
        };
        let first = self.sheet.canvas.page_count() == 0;
        let sheet = &mut self.sheet;
        sheet.canvas.add_page(width, height);
        sheet.x = MARGIN;
        sheet.y = MARGIN;
        sheet.w = width - 2.0 * MARGIN;
        sheet.bottom = height - MARGIN;
        let extra = self.options.watermark.as_ref();
        let lines = status_lines(self.doc, self.options.cancelled, extra);
        self.sheet.canvas.draw_watermark(&lines, 0.88);
        if first && self.options.receipt_stub {
            if self.landscape {
                self.vertical_stub();
            } else {
                self.stub();
            }
        }
        self.header()
    }

    fn receipt_text(&self) -> String {
        let name = &self.doc.issuer.name;
        format!(
            "RECEBEMOS DE {name} OS PRODUTOS/SERVIÇOS CONSTANTES DA NOTA FISCAL ELETRÔNICA \
             INDICADA AO LADO"
        )
    }

    fn number_lines(&self) -> [String; 2] {
        let number = format::document_number(self.doc.number);
        [
            format!("Nº {number}"),
            format!("SÉRIE {:03}", self.doc.series),
        ]
    }

    fn stub(&mut self) {
        let text = self.receipt_text();
        let number = self.number_lines();
        let Sheet {
            canvas, x, y, w, ..
        } = &mut self.sheet;
        let (x, y, w) = (*x, *y, *w);
        let side = 34.0;
        let left = w - side;
        canvas.draw_rect(x, y, left, 8.5);
        let lines = canvas.wrap(&text, left - 2.0 * PAD, INFO);
        canvas.draw_lines(
            x + PAD,
            y + 0.8,
            left - 2.0 * PAD,
            &lines[..lines.len().min(3)],
            INFO,
        );
        canvas.draw_rect(x, y + 8.5, 40.0, 8.0);
        canvas.draw_text(x + PAD, y + 8.8, 38.0, "DATA DE RECEBIMENTO", LABEL);
        canvas.draw_rect(x + 40.0, y + 8.5, left - 40.0, 8.0);
        let label = "IDENTIFICAÇÃO E ASSINATURA DO RECEBEDOR";
        canvas.draw_text(x + 40.0 + PAD, y + 8.8, left - 42.0, label, LABEL);
        canvas.draw_rect(x + left, y, side, 16.5);
        let title = TextStyle::new(10.0).bold().center();
        canvas.draw_text(x + left, y + 2.0, side, "NF-e", title);
        canvas.draw_lines(x + left, y + 7.0, side, &number, VALUE.bold().center());
        canvas.draw_line((x, y + 18.2), (x + w, y + 18.2), Some(1.0));
        self.sheet.y += STUB;
    }

    /// Na paisagem, o canhoto fica à direita, com o texto de baixo para cima.
    fn vertical_stub(&mut self) {
        let text = self.receipt_text();
        let number = self.number_lines();
        self.sheet.w -= STUB;
        let Sheet {
            canvas,
            x,
            y,
            w,
            bottom,
        } = &mut self.sheet;
        let (top, bottom) = (*y, *bottom);
        let left = *x + *w + 3.5;
        canvas.draw_line((left - 1.8, top), (left - 1.8, bottom), Some(1.0));
        let split = bottom - 34.0;
        canvas.draw_rect(left, top, 8.5, split - top);
        let width = split - top - 2.0 * PAD;
        let lines = canvas.wrap(&text, width, INFO);
        for (i, line) in lines.iter().take(3).enumerate() {
            canvas.draw_vertical_text(left + 2.6 + 2.5 * i as f32, split - PAD, width, line, INFO);
        }
        let middle = split - 40.0;
        canvas.draw_rect(left + 8.5, middle, 8.0, 40.0);
        canvas.draw_vertical_text(left + 10.6, split - PAD, 38.0, "DATA DE RECEBIMENTO", LABEL);
        canvas.draw_rect(left + 8.5, top, 8.0, middle - top);
        let label = "IDENTIFICAÇÃO E ASSINATURA DO RECEBEDOR";
        canvas.draw_vertical_text(left + 10.6, middle - PAD, middle - top, label, LABEL);
        canvas.draw_rect(left, split, 16.5, 34.0);
        let title = TextStyle::new(10.0).bold().center();
        canvas.draw_vertical_text(left + 5.0, bottom, 34.0, "NF-e", title);
        for (i, line) in number.iter().enumerate() {
            let x = left + 9.5 + 4.0 * i as f32;
            canvas.draw_vertical_text(x, bottom, 34.0, line, VALUE.bold().center());
        }
    }

    fn header(&mut self) -> Result<(), PdfError> {
        let (x, y, w) = (self.sheet.x, self.sheet.y, self.sheet.w);
        let (kind, key) = (34.0, 86.0);
        let issuer = w - kind - key;
        self.issuer(x, y, issuer);
        self.identification(x + issuer, y, kind);
        self.key(x + issuer + kind, y, key)?;
        self.sheet.y += HEADER_HEIGHT;

        let doc = self.doc;
        let (label, protocol) = self.protocol();
        self.sheet.row(&[
            cell(issuer + kind, "NATUREZA DA OPERAÇÃO", &doc.operation_nature),
            cell(key, label, protocol).style(VALUE.center().shrink()),
        ]);
        let e = &doc.issuer;
        self.sheet.row(&[
            cell(1.0, "INSCRIÇÃO ESTADUAL", &e.state_tax_id),
            cell(
                1.0,
                "INSCRIÇÃO ESTADUAL DO SUBSTITUTO TRIBUTÁRIO",
                &e.substitute_tax_id,
            ),
            cell(1.0, "CNPJ / CPF", format::tax_id(&e.tax_id)),
        ]);
        if self.rtc {
            let regime = doc.tax_regime.map(regime).unwrap_or_default();
            // A NT manda deixar o segundo em branco até definir de onde ele vem.
            self.sheet.row(&[
                cell(1.0, "CÓDIGO DO REGIME TRIBUTÁRIO", regime),
                cell(1.0, "TIPO DE REGIME DE APURAÇÃO DO IBS E DA CBS", ""),
            ]);
        }
        Ok(())
    }

    fn issuer(&mut self, x: f32, y: f32, w: f32) {
        let logo = self.logo;
        let e = &self.doc.issuer;
        let canvas = &mut self.sheet.canvas;
        canvas.draw_rect(x, y, w, HEADER_HEIGHT);
        let (mut x, mut w) = (x + 1.5, w - 3.0);
        if let Some(logo) = logo {
            let side = w * 0.32;
            canvas.draw_image(logo, x, y + 1.5, side, HEADER_HEIGHT - 3.0);
            x += side + 1.5;
            w -= side + 1.5;
        }
        let name = TextStyle::new(9.0).bold().center();
        let text = TextStyle::new(7.0).center();
        let names = canvas.wrap(&e.name, w, name);
        let names = &names[..names.len().min(3)];
        let mut lines = canvas.wrap(&e.address, w, text);
        lines.truncate(2);
        let zip = format::zip_code(&e.zip_code);
        let city = format::join(&[&e.city, &e.state], "/");
        let phone = format::phone(&e.phone);
        for line in [
            e.district.clone(),
            format::join(&[&city, &labeled("CEP", &zip)], " - "),
            labeled("Fone:", &phone),
        ] {
            lines.push(line);
        }
        let height =
            names.len() as f32 * name.line_height() + lines.len() as f32 * text.line_height();
        let top = y + (HEADER_HEIGHT - height).max(0.0) / 2.0;
        let after = canvas.draw_lines(x, top, w, names, name);
        canvas.draw_lines(x, after, w, &lines, text);
    }

    fn identification(&mut self, x: f32, y: f32, w: f32) {
        let number = self.number_lines();
        let page = format!("FOLHA {}/{}", self.sheet.canvas.page_count(), self.pages);
        let kind = if self.doc.inbound { "0" } else { "1" };
        let canvas = &mut self.sheet.canvas;
        canvas.draw_rect(x, y, w, HEADER_HEIGHT);
        canvas.draw_text(x, y + 1.0, w, "DANFE", TextStyle::new(12.0).bold().center());
        let small = TextStyle::new(5.5).center();
        let subtitle = ["DOCUMENTO AUXILIAR DA", "NOTA FISCAL ELETRÔNICA"];
        canvas.draw_lines(x, y + 6.2, w, &subtitle, small);
        canvas.draw_lines(
            x + 3.0,
            y + 12.5,
            18.0,
            &["0 - ENTRADA", "1 - SAÍDA"],
            TextStyle::new(7.0),
        );
        canvas.draw_rect(x + w - 10.0, y + 12.0, 6.0, 6.0);
        let box_style = TextStyle::new(10.0).bold().center();
        canvas.draw_text(x + w - 10.0, y + 13.0, 6.0, kind, box_style);
        let bold = TextStyle::new(8.0).bold().center();
        let [number, series] = number;
        canvas.draw_lines(x, y + 20.0, w, &[number, series, page], bold);
    }

    fn key(&mut self, x: f32, y: f32, w: f32) -> Result<(), PdfError> {
        let key = &self.doc.access_key;
        let contingency = self.contingency_code()?;
        let canvas = &mut self.sheet.canvas;
        canvas.draw_rect(x, y, w, 13.0);
        if !key.is_empty() {
            canvas.draw_barcode_128c(x, y + 1.0, w, 11.0, key)?;
        }
        canvas.draw_rect(x, y + 13.0, w, 7.0);
        canvas.draw_text(x + PAD, y + 13.3, w, "CHAVE DE ACESSO", LABEL);
        let style = TextStyle::new(8.0).bold().center().shrink();
        let formatted = format::access_key(key);
        canvas.draw_text(x + PAD, y + 15.8, w - 2.0 * PAD, &formatted, style);
        canvas.draw_rect(x, y + 20.0, w, HEADER_HEIGHT - 20.0);
        if let Some(code) = contingency {
            return canvas.draw_barcode_128c(x, y + 21.0, w, HEADER_HEIGHT - 22.0, &code);
        }
        let consult = [
            "Consulta de autenticidade no portal nacional da NF-e",
            "www.nfe.fazenda.gov.br/portal ou no site da SEFAZ autorizadora",
        ];
        canvas.draw_lines(
            x,
            y + 23.0,
            w,
            &consult,
            TextStyle::new(7.5).center().shrink(),
        );
        Ok(())
    }

    fn uses_security_form(&self) -> bool {
        let form = matches!(
            self.doc.emission_type,
            EmissionType::FsIa | EmissionType::FsDa
        );
        form && self.doc.protocol.is_none()
    }

    /// Dados da NF-e em contingência com formulário de segurança, que o Manual pede em um
    /// segundo código de barras: UF, `tpEmis`, documento do destinatário, valor, destaque de
    /// ICMS próprio e de ST, dia da emissão e dígito verificador.
    fn contingency_code(&self) -> Result<Option<String>, PdfError> {
        let doc = self.doc;
        if !self.uses_security_form() {
            return Ok(None);
        }
        let state = doc.access_key.get(..2);
        let state = state.ok_or(PdfError::MissingField("a chave de acesso"))?;
        let issued = doc
            .issued_at
            .ok_or(PdfError::MissingField("a data de emissão"))?;
        let recipient = doc.recipient.as_ref().map_or("", |r| &r.tax_id);
        let flag = |v: Option<Cents>| if v.is_some_and(|v| v.0 > 0) { 1 } else { 2 };
        let code = format!(
            "{state}{}{recipient:0>14}{:014}{}{}{:02}",
            doc.emission_type as u8,
            doc.total.0,
            flag(doc.totals.v_icms),
            flag(doc.totals.v_st),
            issued.day()
        );
        Ok(Some(format!("{code}{}", check_digit(&code))))
    }

    fn protocol(&self) -> (&'static str, String) {
        if self.uses_security_form() {
            let code = self.contingency_code().ok().flatten().unwrap_or_default();
            return ("DADOS DA NF-E", format::access_key(&code));
        }
        match &self.doc.protocol {
            Some(p) => {
                let text = format!("{} - {}", p.number, format::date_time(p.at));
                let label = match p.denied {
                    true => "PROTOCOLO DE DENEGAÇÃO DE USO",
                    false => "PROTOCOLO DE AUTORIZAÇÃO DE USO",
                };
                (label, text)
            }
            None => (
                "PROTOCOLO DE AUTORIZAÇÃO DE USO",
                "NF-e SEM AUTORIZAÇÃO DE USO".into(),
            ),
        }
    }

    fn recipient(&mut self) {
        let doc = self.doc;
        let empty = DanfeParty::default();
        let d = doc.recipient.as_ref().unwrap_or(&empty);
        let issued = doc.issued_at.map(|at| format::date(at.date()));
        let exit = doc.exit_at.map(|at| format::date(at.date()));
        let time = doc.exit_at.map(format::time);
        let sheet = &mut self.sheet;
        sheet.section("DESTINATÁRIO / REMETENTE");
        sheet.row(&[
            cell(120.0, "NOME / RAZÃO SOCIAL", &d.name),
            cell(46.0, "CNPJ / CPF", format::tax_id(&d.tax_id)),
            cell(34.0, "DATA DE EMISSÃO", issued.unwrap_or_default()),
        ]);
        sheet.row(&[
            cell(94.0, "ENDEREÇO", &d.address),
            cell(48.0, "BAIRRO / DISTRITO", &d.district),
            cell(24.0, "CEP", format::zip_code(&d.zip_code)),
            cell(34.0, "DATA DE ENTRADA / SAÍDA", exit.unwrap_or_default()),
        ]);
        sheet.row(&[
            cell(72.0, "MUNICÍPIO", &d.city),
            cell(34.0, "FONE / FAX", format::phone(&d.phone)),
            cell(12.0, "UF", &d.state),
            cell(48.0, "INSCRIÇÃO ESTADUAL", &d.state_tax_id),
            cell(34.0, "HORA DE SAÍDA", time.unwrap_or_default()),
        ]);
    }

    /// Desenha as duplicatas e devolve o texto das que não couberam.
    fn billing(&mut self) -> Option<String> {
        let doc = self.doc;
        if doc.invoice.is_none() && doc.installments.is_empty() {
            return None;
        }
        self.sheet.section("FATURA / DUPLICATAS");
        if let Some(invoice) = &doc.invoice {
            let Sheet {
                canvas, x, y, w, ..
            } = &mut self.sheet;
            canvas.draw_rect(*x, *y, *w, 3.6);
            canvas.draw_text(*x + PAD, *y + 0.5, *w - 2.0 * PAD, invoice, INFO);
            *y += 3.6;
        }
        let text = |d: &crate::DanfeInstallment| {
            let due = format::iso_date(&d.due_date);
            format!("{}   {due}   R$ {}", d.number, money(d.value))
        };
        let shown = doc.installments.len().min(MAX_INSTALLMENTS);
        let (shown, hidden) = doc.installments.split_at(shown);
        let columns = if self.landscape { 6 } else { 4 };
        for row in shown.chunks(columns) {
            let Sheet {
                canvas, x, y, w, ..
            } = &mut self.sheet;
            let width = *w / columns as f32;
            for (i, d) in row.iter().enumerate() {
                let left = *x + i as f32 * width;
                let style = TextStyle::new(6.5).center().shrink();
                canvas.draw_text(left + PAD, *y + 0.6, width - 2.0 * PAD, &text(d), style);
                canvas.draw_rect(left, *y, width, 3.8);
            }
            *y += 3.8;
        }
        let hidden: Vec<String> = hidden.iter().map(text).collect();
        (!hidden.is_empty()).then(|| format!("Outras duplicatas: {}", hidden.join("; ")))
    }

    fn classic_totals(&mut self) {
        let t = &self.doc.totals;
        let sheet = &mut self.sheet;
        sheet.section("CÁLCULO DO IMPOSTO");
        sheet.row(&[
            amount("BASE DE CÁLCULO DO ICMS", t.v_bc),
            amount("VALOR DO ICMS", t.v_icms),
            amount("BASE DE CÁLCULO DO ICMS ST", t.v_bc_st),
            amount("VALOR DO ICMS ST", t.v_st),
            amount("VALOR TOTAL DOS PRODUTOS", t.v_prod),
        ]);
        sheet.row(&[
            amount("VALOR DO FRETE", t.v_frete),
            amount("VALOR DO SEGURO", t.v_seg),
            amount("DESCONTO", t.v_desc),
            amount("OUTRAS DESPESAS ACESSÓRIAS", t.v_outro),
            amount("VALOR DO IPI", t.v_ipi),
            bold_amount("VALOR TOTAL DA NOTA", self.doc.total),
        ]);
        self.optional_icms();
    }

    /// Campos que a NT 2026.010 trata como facultativos: só saem se têm valor.
    fn optional_icms(&mut self) {
        let t = &self.doc.totals;
        self.optional_row(&[
            ("VALOR DO FCP", t.v_fcp),
            ("VALOR DO FCP RETIDO POR ST", t.v_fcp_st),
            ("VALOR DO DIFAL NA UF DE DESTINO", t.v_icms_uf_dest),
            ("VALOR DO FCP NA UF DE DESTINO", t.v_fcp_uf_dest),
        ]);
        self.optional_row(&[
            ("BC DO ICMS MONOFÁSICO", t.q_bc_mono),
            ("VALOR DO ICMS MONOFÁSICO", t.v_icms_mono),
            ("BC DO ICMS MONOFÁSICO POR RETENÇÃO", t.q_bc_mono_reten),
            ("VALOR DO ICMS MONOFÁSICO POR RETENÇÃO", t.v_icms_mono_reten),
        ]);
    }

    fn optional_row(&mut self, fields: &[(&'static str, Option<Cents>)]) {
        if fields.iter().any(|(_, v)| v.is_some_and(|v| v.0 != 0)) {
            let cells: Vec<Cell> = fields.iter().map(|&(label, v)| amount(label, v)).collect();
            self.sheet.row(&cells);
        }
    }

    fn rtc_totals(&mut self) {
        let t = &self.doc.totals;
        let sheet = &mut self.sheet;
        sheet.section("TOTAL DOS PRODUTOS E TOTAL DA NOTA");
        sheet.row(&[
            amount("VALOR TOTAL DOS PRODUTOS", t.v_prod),
            amount("VALOR DO FRETE", t.v_frete),
            amount("VALOR DO SEGURO", t.v_seg),
            amount("DESCONTO", t.v_desc),
            amount("OUTRAS DESPESAS", t.v_outro),
            bold_amount("VALOR TOTAL DA NOTA", self.doc.total),
        ]);
        sheet.section("TOTAL DO ICMS / IPI");
        sheet.row(&[
            amount("BASE DE CÁLCULO DO ICMS", t.v_bc),
            amount("VALOR DO ICMS", t.v_icms),
            amount("BASE DE CÁLCULO DO ICMS ST", t.v_bc_st),
            amount("VALOR DO ICMS ST", t.v_st),
            amount("VALOR DO IPI", t.v_ipi),
        ]);
        self.optional_icms();
        let r = self.doc.reform_totals.clone().unwrap_or_default();
        self.sheet.section("TOTAL DO IBS / CBS / IS");
        self.sheet.row(&[
            amount("VALOR DA CBS", r.v_cbs),
            amount("VALOR DO IBS UF", r.v_ibs_uf),
            amount("VALOR DO IBS MUNICÍPIO", r.v_ibs_mun),
            amount("VALOR DO IMPOSTO SELETIVO", r.v_is),
        ]);
        self.optional_row(&[
            ("VALOR DO IBS MONOFÁSICO", r.v_ibs_mono),
            ("VALOR DA CBS MONOFÁSICA", r.v_cbs_mono),
            ("VALOR DO IBS MONOFÁSICO POR RETENÇÃO", r.v_ibs_mono_reten),
            ("VALOR DA CBS MONOFÁSICA POR RETENÇÃO", r.v_cbs_mono_reten),
        ]);
    }

    fn issqn(&mut self) {
        let Some(t) = &self.doc.issqn else { return };
        self.sheet.section("CÁLCULO DO ISSQN");
        self.sheet.row(&[
            cell(
                1.0,
                "INSCRIÇÃO MUNICIPAL",
                &self.doc.issuer.municipal_tax_id,
            ),
            amount("VALOR TOTAL DOS SERVIÇOS", t.v_serv),
            amount("BASE DE CÁLCULO DO ISSQN", t.v_bc),
            amount("VALOR DO ISSQN", t.v_iss),
        ]);
    }

    fn transport(&mut self) {
        let t = &self.doc.transport;
        let has_details = t.carrier.is_some() || !t.volumes.is_empty() || !t.plate.is_empty();
        if self.rtc && !has_details {
            return;
        }
        let empty = DanfeParty::default();
        let c = t.carrier.as_ref().unwrap_or(&empty);
        let sheet = &mut self.sheet;
        sheet.section("TRANSPORTADOR / VOLUMES TRANSPORTADOS");
        sheet.row(&[
            cell(72.0, "RAZÃO SOCIAL", &c.name),
            cell(34.0, "FRETE POR CONTA", freight(&t.freight_mode)),
            cell(24.0, "CÓDIGO ANTT", &t.rntc),
            cell(24.0, "PLACA DO VEÍCULO", &t.plate),
            cell(10.0, "UF", &t.plate_state),
            cell(36.0, "CNPJ / CPF", format::tax_id(&c.tax_id)),
        ]);
        sheet.row(&[
            cell(94.0, "ENDEREÇO", &c.address),
            cell(60.0, "MUNICÍPIO", &c.city),
            cell(10.0, "UF", &c.state),
            cell(36.0, "INSCRIÇÃO ESTADUAL", &c.state_tax_id),
        ]);
        // Com mais volumes, os outros vão para as informações complementares.
        let v = t.volumes.first().cloned().unwrap_or_default();
        sheet.row(&[
            cell(1.0, "QUANTIDADE", v.quantity),
            cell(1.4, "ESPÉCIE", v.species),
            cell(1.4, "MARCA", v.brand),
            cell(1.4, "NUMERAÇÃO", v.number),
            cell(1.0, "PESO BRUTO", v.gross_weight).number(),
            cell(1.0, "PESO LÍQUIDO", v.net_weight).number(),
        ]);
    }

    fn info_lines(&self, installments: Option<String>) -> Vec<String> {
        let doc = self.doc;
        let mut lines = Vec::new();
        if let Some((at, reason)) = &doc.contingency {
            let at = format::date_time(*at);
            lines.push(format!("DANFE em contingência, impresso em decorrência de problemas técnicos. Início: {at}. Motivo: {reason}"));
        }
        lines.extend(doc.additional_info.iter().cloned());
        lines.extend(installments);
        for v in doc.transport.volumes.iter().skip(1) {
            let weights = format!("peso bruto {}, líquido {}", v.gross_weight, v.net_weight);
            let volume = format::join(&[&v.quantity, &v.species, &v.brand, &v.number], " ");
            lines.push(format!("Volume: {volume}, {weights}"));
        }
        let width = self.info_width() - 2.0 * PAD;
        self.sheet.canvas.wrap(&lines.join("\n"), width, INFO)
    }

    fn has_qr_code(&self) -> bool {
        self.doc.qr_code.is_some()
    }

    fn qr_width(&self) -> f32 {
        if self.has_qr_code() { 36.0 } else { 0.0 }
    }

    /// Largura das informações complementares. O resto é do fisco e do QR Code.
    fn info_width(&self) -> f32 {
        (self.sheet.w - self.qr_width()) * 0.66
    }

    /// Altura do quadro de dados adicionais, com o título: a do texto, dentro do que deixa
    /// espaço para os itens.
    fn info_block_height(&self, lines: &[String]) -> f32 {
        let text = 8.0 + lines.len() as f32 * INFO.line_height();
        let smallest = if self.has_qr_code() { 40.0 } else { 24.0 };
        let room = self.sheet.bottom - self.sheet.y;
        text.clamp(smallest, (room * 0.45).max(smallest))
    }

    /// Desenha o quadro no pé da primeira página e devolve as linhas que não couberam.
    fn info_block(&mut self, lines: &[String], height: f32) -> Result<Vec<String>, PdfError> {
        let qr = self.qr_width();
        let info = self.info_width();
        self.sheet.section("DADOS ADICIONAIS");
        let height = height - 4.4;
        let Sheet {
            canvas, x, y, w, ..
        } = &mut self.sheet;
        let (x, y, w) = (*x, *y, *w);
        canvas.draw_rect(x, y, info, height);
        canvas.draw_text(x + PAD, y + 0.3, info, "INFORMAÇÕES COMPLEMENTARES", LABEL);
        canvas.draw_rect(x + info, y, w - info - qr, height);
        canvas.draw_text(x + info + PAD, y + 0.3, info, "RESERVADO AO FISCO", LABEL);
        if let Some(data) = &self.doc.qr_code {
            canvas.draw_rect(x + w - qr, y, qr, height);
            canvas.draw_qrcode(x + w - qr + 1.0, y + (height - 34.0) / 2.0, 34.0, data)?;
        }
        let room = ((height - 3.2) / INFO.line_height()).floor().max(0.0) as usize;
        // A última linha avisa que o texto continua.
        let shown = if lines.len() > room {
            room.saturating_sub(1)
        } else {
            lines.len()
        };
        let (shown, rest) = lines.split_at(shown);
        let after = canvas.draw_lines(x + PAD, y + 2.6, info - 2.0 * PAD, shown, INFO);
        if !rest.is_empty() {
            let notice = "Continua na próxima folha";
            canvas.draw_text(x + PAD, after, info - 2.0 * PAD, notice, INFO.bold());
        }
        Ok(rest.to_vec())
    }

    /// Continua as informações complementares na folha atual e devolve o que sobrar.
    fn info_continuation(&mut self, lines: Vec<String>) -> Vec<String> {
        let room = self.sheet.bottom - self.sheet.y - 4.4 - 1.5;
        let count = (room / INFO.line_height()).floor().max(0.0) as usize;
        if count == 0 {
            return lines;
        }
        let (shown, rest) = lines.split_at(count.min(lines.len()));
        self.sheet.section("DADOS ADICIONAIS (CONTINUAÇÃO)");
        let height = shown.len() as f32 * INFO.line_height() + 1.5;
        let Sheet {
            canvas, x, y, w, ..
        } = &mut self.sheet;
        canvas.draw_rect(*x, *y, *w, height);
        canvas.draw_lines(*x + PAD, *y + 0.6, *w - 2.0 * PAD, shown, INFO);
        *y += height;
        rest.to_vec()
    }

    fn columns(&self) -> &'static [Column] {
        if self.rtc { &RTC } else { &CLASSIC }
    }

    /// Itens na primeira página. O quadro vai até o pé, mesmo com poucos itens.
    fn items_first_page(&mut self, bottom: f32) -> Option<Position> {
        let start = Position {
            item: 0,
            rest: None,
        };
        if bottom - self.sheet.y < 4.4 + min_height() {
            // Sem espaço: a tabela começa na próxima folha.
            return (!self.doc.items.is_empty()).then_some(start);
        }
        self.items(start, bottom, true)
    }

    /// Desenha itens até `bottom`. Devolve de onde continuar, ou `None` se acabaram.
    fn items(&mut self, from: Position, bottom: f32, fill: bool) -> Option<Position> {
        let columns = self.columns();
        self.sheet.section("DADOS DOS PRODUTOS / SERVIÇOS");
        let mut table = Table::start(&mut self.sheet, columns);
        let Position { mut item, mut rest } = from;
        while let Some(current) = self.doc.items.get(item) {
            let cells = rest.take().unwrap_or_else(|| {
                let cells = if self.rtc {
                    rtc_cells(current)
                } else {
                    classic_cells(current)
                };
                wrap_row(&self.sheet, columns, cells)
            });
            if let Some(left) = table.row(&mut self.sheet, cells, bottom) {
                table.finish(&mut self.sheet, bottom);
                return Some(Position {
                    item,
                    rest: Some(left),
                });
            }
            item += 1;
        }
        let end = if fill { bottom } else { self.sheet.y };
        table.finish(&mut self.sheet, end);
        None
    }
}

/// Próximo item a imprimir e, se ele foi partido, as linhas que faltam.
struct Position {
    item: usize,
    rest: Option<Vec<CellLines>>,
}

fn amount(label: &'static str, value: Option<Cents>) -> Cell {
    cell(1.0, label, value.map(money).unwrap_or_default()).number()
}

fn bold_amount(label: &'static str, value: Cents) -> Cell {
    let cell = cell(1.0, label, money(value));
    cell.style(VALUE.bold().right().shrink())
}

fn labeled(label: &str, value: &str) -> String {
    match value {
        "" => String::new(),
        value => format!("{label} {value}"),
    }
}

fn regime(regime: TaxRegime) -> &'static str {
    match regime {
        TaxRegime::SimplesNacional => "1 - SIMPLES NACIONAL",
        TaxRegime::SimplesExcess => "2 - SIMPLES NACIONAL, EXCESSO DE SUBLIMITE",
        TaxRegime::Normal => "3 - REGIME NORMAL",
        TaxRegime::Mei => "4 - MEI",
        _ => "",
    }
}

fn freight(mode: &str) -> &str {
    match mode {
        "0" => "0 - Remetente (CIF)",
        "1" => "1 - Destinatário (FOB)",
        "2" => "2 - Terceiros",
        "3" => "3 - Próprio, remetente",
        "4" => "4 - Próprio, destinatário",
        "9" => "9 - Sem frete",
        other => other,
    }
}

/// Módulo 11 com pesos de 2 a 9, como o da chave de acesso. A letra do CNPJ alfanumérico
/// vale o código ASCII menos 48.
fn check_digit(code: &str) -> u32 {
    let digits = code
        .bytes()
        .rev()
        .map(|b| u32::from(b.saturating_sub(b'0')));
    let sum: u32 = digits
        .zip((2..=9).cycle())
        .map(|(d, weight)| d * weight)
        .sum();
    match sum % 11 {
        0 | 1 => 0,
        rest => 11 - rest,
    }
}

fn number(value: String) -> CellLines {
    vec![Line::Number(value)]
}

fn description(item: &DanfeItem) -> CellLines {
    let mut lines = vec![Line::Text(item.description.clone())];
    lines.extend(item.notes.iter().cloned().map(Line::Note));
    let discount = [("Desconto", item.discount)];
    for (label, value) in discount.into_iter().filter(|(_, v)| v.0 != 0) {
        lines.push(Line::Note(format!("{label}: {}", money(value))));
    }
    lines
}

fn rate(tax: &DanfeTax) -> String {
    let rate = tax.rate.as_deref().map(|r| format::decimal(r, 2));
    match &tax.per_unit {
        Some(_) => rate.unwrap_or_default(),
        None => rate.map(|r| format!("{r}%")).unwrap_or_default(),
    }
}

fn classic_cells(item: &DanfeItem) -> Vec<CellLines> {
    let icms = item.tax(DanfeTaxKind::Icms);
    let ipi = item.tax(DanfeTaxKind::Ipi);
    let base = |t: &DanfeTax| t.base.as_deref().map(|b| format::decimal(b, 2));
    let value = |t: &DanfeTax| t.value.map(money);
    let rate = |t: &DanfeTax| t.rate.as_deref().map(|r| format::decimal(r, 2));
    let of = |tax: Option<&DanfeTax>, get: &dyn Fn(&DanfeTax) -> Option<String>| {
        number(tax.and_then(get).unwrap_or_else(|| "0,00".into()))
    };
    vec![
        vec![Line::Text(item.code.clone())],
        description(item),
        number(item.ncm.clone()),
        number(item.cst.clone()),
        number(item.cfop.clone()),
        number(item.unit.clone()),
        number(format::decimal(&item.quantity, 2)),
        number(format::decimal(&item.unit_price, 2)),
        number(money(item.total)),
        of(icms, &base),
        of(icms, &value),
        of(ipi, &value),
        of(icms, &rate),
        of(ipi, &rate),
    ]
}

/// Células do modelo da NT 2026.010. O tributo que não está no XML fica sem valor.
fn rtc_cells(item: &DanfeItem) -> Vec<CellLines> {
    use DanfeTaxKind::{Cbs, IbsMun, IbsUf, Icms, Ipi, Is};
    let base = |kind| {
        let base = item.tax(kind).and_then(|t| t.base.as_deref());
        base.map(|b| format::decimal(b, 2)).unwrap_or_default()
    };
    let rate_of = |kind| item.tax(kind).map(rate).unwrap_or_default();
    let value = |kind| {
        item.tax(kind)
            .and_then(|t| t.value)
            .map(money)
            .unwrap_or_default()
    };
    let grid = |get: &dyn Fn(DanfeTaxKind) -> String| -> CellLines {
        [
            [("ICMS", Icms), ("CBS", Cbs)],
            [("IBS UF", IbsUf), ("IPI", Ipi)],
            [("IBS MUN", IbsMun), ("IS", Is)],
        ]
        .into_iter()
        .map(|row| Line::Pairs(row.map(|(label, kind)| (label, get(kind))).into()))
        .collect()
    };
    let bases = [("ICMS", Icms), ("IBS / CBS", Cbs), ("IS", Is), ("IPI", Ipi)];
    let mut bases: CellLines = bases
        .into_iter()
        .map(|(label, kind)| Line::Pairs(vec![(label, base(kind))]))
        .collect();
    let (mut rates, mut values) = (grid(&rate_of), grid(&value));

    let mut unit_notes = Vec::new();
    for tax in &item.taxes {
        let Some(label) = specific_label(tax) else {
            continue;
        };
        let base = tax.base.as_deref().map(|b| format::decimal(b, 2));
        bases.push(Line::Pairs(vec![(label, base.unwrap_or_default())]));
        rates.push(Line::Pairs(vec![(label, rate(tax))]));
        values.push(Line::Pairs(vec![(
            label,
            tax.value.map(money).unwrap_or_default(),
        )]));
        if let Some(unit) = &tax.per_unit {
            unit_notes.push(unit.clone());
        }
    }
    let mut text = description(item);
    if let Some(unit) = unit_notes.first() {
        let note = format!("Alíquotas específicas em R$ por {unit}; bases em quantidade");
        text.push(Line::Note(note));
    }
    let codes = [
        ("Cód.", &item.code),
        ("NCM", &item.ncm),
        ("cClassTrib", &item.c_class_trib),
    ];
    let codes = codes.map(|(label, value)| match value.as_str() {
        "" => String::new(),
        value => format!("[{label} {value}]"),
    });
    text.push(Line::Note(format::join(
        &codes.each_ref().map(String::as_str),
        " ",
    )));
    vec![
        text,
        vec![
            Line::Pairs(vec![("CST", item.cst.clone())]),
            Line::Pairs(vec![("CFOP", item.cfop.clone())]),
        ],
        vec![
            Line::Number(format::decimal(&item.quantity, 2)),
            Line::Number(item.unit.clone()),
        ],
        number(format::decimal(&item.unit_price, 2)),
        number(money(item.total)),
        bases,
        rates,
        values,
    ]
}

/// Rótulo dos tributos que saem em linha própria: os de alíquota por unidade.
fn specific_label(tax: &DanfeTax) -> Option<&'static str> {
    use DanfeTaxKind as Kind;
    Some(match tax.kind {
        Kind::IcmsMono => "ICMS MONO",
        Kind::IcmsMonoReten => "ICMS MONO RETEN.",
        Kind::IcmsMonoRet => "ICMS MONO RETIDO",
        Kind::IbsMono => "IBS MONO",
        Kind::CbsMono => "CBS MONO",
        Kind::IbsMonoReten => "IBS MONO RETEN.",
        Kind::CbsMonoReten => "CBS MONO RETEN.",
        Kind::IbsMonoRet => "IBS MONO RETIDO",
        Kind::CbsMonoRet => "CBS MONO RETIDO",
        Kind::Is if tax.per_unit.is_some() => "IS POR UNIDADE",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colunas_e_digito_verificador() {
        for columns in [&CLASSIC[..], &RTC[..]] {
            assert!(
                columns.iter().all(|c| c.weight >= 7.0),
                "coluna estreita demais"
            );
        }
        // Mesma conta da chave de acesso.
        let key = "3527031234567800019955001000000123100000123";
        let expected = fiscal_core::xml_builder::access_key::calculate_mod11(key);
        assert_eq!(check_digit(key), u32::from(expected));
    }
}
