//! Tabela que continua nas páginas seguintes.

use super::sheet::{PAD, Sheet};
use crate::engine::canvas::{Align, TextStyle};

pub(crate) struct Column {
    pub(crate) title: &'static str,
    pub(crate) weight: f32,
    pub(crate) align: Align,
}

pub(crate) const fn column(title: &'static str, weight: f32, align: Align) -> Column {
    Column {
        title,
        weight,
        align,
    }
}

/// Uma linha de texto dentro de uma célula.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Line {
    Text(String),
    /// Número: não é quebrado, e a letra diminui se não couber.
    Number(String),
    /// Texto secundário, em cinza.
    Note(String),
    /// Pares de rótulo e valor, lado a lado, em partes iguais.
    Pairs(Vec<(&'static str, String)>),
}

/// Conteúdo de uma célula, que é quebrado na largura da coluna ao desenhar.
pub(crate) type CellLines = Vec<Line>;

/// Corpo do texto e altura das linhas da tabela.
const TEXT: TextStyle = TextStyle::new(6.0);
const HEAD: TextStyle = TextStyle::new(5.2).bold().center().shrink();
const HEAD_HEIGHT: f32 = 5.4;

/// Larguras das colunas na largura atual da folha.
fn widths(sheet: &Sheet, columns: &[Column]) -> Vec<f32> {
    let total: f32 = columns.iter().map(|c| c.weight).sum();
    columns.iter().map(|c| sheet.w * c.weight / total).collect()
}

/// Altura do cabeçalho mais uma linha de texto.
pub(crate) fn min_height() -> f32 {
    HEAD_HEIGHT + TEXT.line_height() + 1.0
}

/// Quebra os textos na largura de cada coluna.
pub(crate) fn wrap_row(sheet: &Sheet, columns: &[Column], cells: Vec<CellLines>) -> Vec<CellLines> {
    let widths = widths(sheet, columns);
    let wrap = |text: &str, width: f32| sheet.canvas.wrap(text, width - 2.0 * PAD, TEXT);
    let wrap_cell = |(cell, width): (CellLines, f32)| {
        cell.into_iter()
            .flat_map(|line| match line {
                Line::Text(t) => wrap(&t, width).into_iter().map(Line::Text).collect(),
                Line::Note(t) => wrap(&t, width).into_iter().map(Line::Note).collect(),
                whole => vec![whole],
            })
            .collect()
    };
    cells.into_iter().zip(widths).map(wrap_cell).collect()
}

/// Tabela em uma página: cabeçalho, linhas e, no fim, as bordas.
pub(crate) struct Table<'a> {
    columns: &'a [Column],
    top: f32,
    rows: usize,
}

impl<'a> Table<'a> {
    pub(crate) fn start(sheet: &mut Sheet, columns: &'a [Column]) -> Self {
        let top = sheet.y;
        sheet
            .canvas
            .fill_rect(sheet.x, top, sheet.w, HEAD_HEIGHT, 0.96);
        let mut x = sheet.x;
        for (column, width) in columns.iter().zip(widths(sheet, columns)) {
            let lines: Vec<&str> = column.title.split('\n').collect();
            let height = lines.len() as f32 * HEAD.line_height();
            let y = top + (HEAD_HEIGHT - height) / 2.0;
            let inner = width - 2.0 * PAD;
            sheet.canvas.draw_lines(x + PAD, y, inner, &lines, HEAD);
            x += width;
        }
        sheet.y += HEAD_HEIGHT;
        let (left, right) = ((sheet.x, sheet.y), (sheet.x + sheet.w, sheet.y));
        sheet.canvas.draw_line(left, right, None);
        Self {
            columns,
            top,
            rows: 0,
        }
    }

    /// Desenha a linha até `bottom` e devolve o que sobrou para a próxima página.
    pub(crate) fn row(
        &mut self,
        sheet: &mut Sheet,
        mut cells: Vec<CellLines>,
        bottom: f32,
    ) -> Option<Vec<CellLines>> {
        let step = TEXT.line_height();
        let needed = cells.iter().map(Vec::len).max().unwrap_or(0);
        let room = ((bottom - sheet.y - 1.0) / step).floor().max(0.0) as usize;
        // Linha que não cabe só é partida se está no topo da tabela.
        if needed > room && self.rows > 0 {
            return Some(cells);
        }
        let rest: Vec<CellLines> = cells
            .iter_mut()
            .map(|cell| cell.split_off(cell.len().min(room.max(1))))
            .collect();
        if self.rows > 0 {
            let (left, right) = ((sheet.x, sheet.y), (sheet.x + sheet.w, sheet.y));
            sheet.canvas.draw_line(left, right, Some(0.5));
        }
        let mut x = sheet.x;
        let used = cells.iter().map(Vec::len).max().unwrap_or(0);
        for ((cell, column), width) in cells
            .iter()
            .zip(self.columns)
            .zip(widths(sheet, self.columns))
        {
            for (i, line) in cell.iter().enumerate() {
                let y = sheet.y + 0.5 + i as f32 * step;
                draw_line(sheet, x + PAD, y, width - 2.0 * PAD, line, column.align);
            }
            x += width;
        }
        sheet.y += used as f32 * step + 1.0;
        self.rows += 1;
        rest.iter().any(|cell| !cell.is_empty()).then_some(rest)
    }

    /// Fecha a tabela em `bottom`, com as divisões das colunas.
    pub(crate) fn finish(self, sheet: &mut Sheet, bottom: f32) {
        sheet
            .canvas
            .draw_rect(sheet.x, self.top, sheet.w, bottom - self.top);
        let mut x = sheet.x;
        let widths = widths(sheet, self.columns);
        for width in &widths[..widths.len() - 1] {
            x += width;
            sheet.canvas.draw_line((x, self.top), (x, bottom), None);
        }
        sheet.y = bottom;
    }
}

fn draw_line(sheet: &mut Sheet, x: f32, y: f32, w: f32, line: &Line, align: Align) {
    let style = TextStyle { align, ..TEXT };
    match line {
        Line::Text(text) => sheet.canvas.draw_text(x, y, w, text, style),
        Line::Number(text) => sheet.canvas.draw_text(x, y, w, text, style.shrink()),
        Line::Note(text) => sheet.canvas.draw_text(x, y, w, text, style.gray(0.3)),
        Line::Pairs(pairs) => {
            let gap = 1.2;
            let width = (w - gap * (pairs.len() - 1) as f32) / pairs.len() as f32;
            let mut x = x;
            for (label, value) in pairs {
                let label_style = TextStyle::new(5.0).gray(0.3);
                let used = sheet.canvas.text_width(label_style, label) + 0.4;
                sheet.canvas.draw_text(x, y + 0.2, used, label, label_style);
                let value_style = TextStyle::new(5.5).right().shrink();
                sheet
                    .canvas
                    .draw_text(x + used, y + 0.1, width - used, value, value_style);
                x += width + gap;
            }
        }
    }
}
