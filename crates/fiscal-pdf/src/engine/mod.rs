//! Desenho em milímetros sobre o `pdf-writer`.

pub(crate) mod barcode;
pub(crate) mod canvas;
#[cfg(feature = "embed-fonts")]
pub(crate) mod embedded;
pub(crate) mod font;
pub(crate) mod image;
pub(crate) mod qrcode;
