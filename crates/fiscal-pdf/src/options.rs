/// Posição da folha A4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    /// Retrato.
    Portrait,
    /// Paisagem.
    Landscape,
}

/// Modelo do DANFE.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum DanfeLayout {
    /// [`Rtc`](Self::Rtc) se a nota tem IBS, CBS ou Imposto Seletivo ou foi emitida a
    /// partir de 01/12/2026. Nos demais casos, [`Classic`](Self::Classic).
    #[default]
    Auto,
    /// Modelo do Manual de Orientação do Contribuinte, sem os tributos da reforma.
    Classic,
    /// Modelo da NT 2026.010 v1.10, com IBS, CBS e Imposto Seletivo.
    Rtc,
}

/// Papel do DANFCE.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DanfcePaper {
    /// Bobina de 80 mm, com 72 mm de impressão.
    #[default]
    Mm80,
    /// Bobina de 58 mm, com 48 mm de impressão.
    Mm58,
    /// Folha A4.
    A4,
}

/// Fontes TrueType embutidas no PDF, no lugar de Helvetica e Courier.
///
/// Use uma fonte cuja licença permita embutir.
#[cfg(feature = "embed-fonts")]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct EmbeddedFonts {
    /// Conteúdo do arquivo `.ttf` do texto normal.
    pub regular: Vec<u8>,
    /// Conteúdo do arquivo `.ttf` do negrito. Sem ele, o negrito usa a normal.
    pub bold: Option<Vec<u8>>,
}

#[cfg(feature = "embed-fonts")]
impl EmbeddedFonts {
    /// Fontes a partir do conteúdo dos arquivos `.ttf`.
    pub fn new(regular: Vec<u8>, bold: Option<Vec<u8>>) -> Self {
        Self { regular, bold }
    }
}

/// Opções do DANFE.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfeOptions {
    /// Posição da folha. `None` segue o `tpImp` da nota.
    pub orientation: Option<Orientation>,
    /// Modelo do documento.
    pub layout: DanfeLayout,
    /// Logo do emitente, em JPEG ou, com a feature `png`, em PNG.
    pub logo: Option<Vec<u8>>,
    /// Imprime o canhoto. O padrão é `true`.
    pub receipt_stub: bool,
    /// Marca a nota como cancelada, mesmo sem o evento no XML.
    pub cancelled: bool,
    /// Texto a mais na marca d'água.
    pub watermark: Option<String>,
    /// Fontes embutidas.
    #[cfg(feature = "embed-fonts")]
    pub fonts: Option<EmbeddedFonts>,
}

impl Default for DanfeOptions {
    fn default() -> Self {
        Self {
            orientation: None,
            layout: DanfeLayout::Auto,
            logo: None,
            receipt_stub: true,
            cancelled: false,
            watermark: None,
            #[cfg(feature = "embed-fonts")]
            fonts: None,
        }
    }
}

/// Opções do DANFCE.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct DanfceOptions {
    /// Papel.
    pub paper: DanfcePaper,
    /// Logo do emitente, em JPEG ou, com a feature `png`, em PNG.
    pub logo: Option<Vec<u8>>,
    /// Imprime os itens. Com `false`, sai o DANFE resumido, só com os totais.
    pub items: bool,
    /// Marca a nota como cancelada, mesmo sem o evento no XML.
    pub cancelled: bool,
    /// Identificação da via, como `Via do consumidor`. A nota emitida em contingência
    /// offline é impressa em duas vias: gere um PDF para cada uma.
    pub copy_label: Option<String>,
    /// Fontes embutidas.
    #[cfg(feature = "embed-fonts")]
    pub fonts: Option<EmbeddedFonts>,
}

impl Default for DanfceOptions {
    fn default() -> Self {
        Self {
            paper: DanfcePaper::default(),
            logo: None,
            items: true,
            cancelled: false,
            copy_label: None,
            #[cfg(feature = "embed-fonts")]
            fonts: None,
        }
    }
}
