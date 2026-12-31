//! Quadros e campos dos formulários A4.

use crate::engine::canvas::{Canvas, TextStyle};

/// Título de campo: pequeno e cinza.
pub(crate) const LABEL: TextStyle = TextStyle::new(5.0).gray(0.35);
/// Conteúdo de campo.
pub(crate) const VALUE: TextStyle = TextStyle::new(7.5);
/// Título de quadro.
const TITLE: TextStyle = TextStyle::new(6.5).bold();
/// Distância do texto à borda.
pub(crate) const PAD: f32 = 0.8;
/// Altura de uma linha de campos.
pub(crate) const ROW: f32 = 6.4;

/// Campo de um quadro.
pub(crate) struct Cell {
    /// Parte da largura da linha, em relação à soma das outras.
    weight: f32,
    label: &'static str,
    value: String,
    style: TextStyle,
}

pub(crate) fn cell(weight: f32, label: &'static str, value: impl Into<String>) -> Cell {
    Cell {
        weight,
        label,
        value: value.into(),
        style: VALUE,
    }
}

impl Cell {
    pub(crate) fn style(mut self, style: TextStyle) -> Self {
        self.style = style;
        self
    }

    /// Alinha à direita e diminui a letra se não couber, para não cortar o valor.
    pub(crate) fn number(self) -> Self {
        let style = self.style.right().shrink();
        self.style(style)
    }
}

/// Área útil da página atual, com a posição do próximo quadro.
pub(crate) struct Sheet {
    pub(crate) canvas: Canvas,
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    /// Fim da área útil.
    pub(crate) bottom: f32,
}

impl Sheet {
    pub(crate) fn section(&mut self, title: &str) {
        let height = 3.6;
        self.y += 0.8;
        self.canvas.fill_rect(self.x, self.y, self.w, height, 0.93);
        self.canvas.draw_rect(self.x, self.y, self.w, height);
        let (x, y) = (self.x + PAD, self.y + 0.5);
        self.canvas
            .draw_text(x, y, self.w - 2.0 * PAD, title, TITLE);
        self.y += height;
    }

    /// Desenha uma linha de campos que ocupa toda a largura.
    pub(crate) fn row(&mut self, cells: &[Cell]) {
        let total: f32 = cells.iter().map(|c| c.weight).sum();
        let mut x = self.x;
        for cell in cells {
            let width = self.w * cell.weight / total;
            self.field(x, self.y, width, ROW, cell);
            x += width;
        }
        self.y += ROW;
    }

    pub(crate) fn field(&mut self, x: f32, y: f32, w: f32, h: f32, cell: &Cell) {
        self.canvas.draw_rect(x, y, w, h);
        let inner = w - 2.0 * PAD;
        let label = LABEL.shrink();
        self.canvas
            .draw_text(x + PAD, y + 0.3, inner, cell.label, label);
        self.canvas
            .draw_text(x + PAD, y + 2.6, inner, &cell.value, cell.style);
    }
}
