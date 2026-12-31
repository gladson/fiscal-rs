//! QR Code vetorial.

use qrcode::{EcLevel, QrCode};

use crate::PdfError;

/// Margem clara de cada lado, em módulos.
pub(crate) const QUIET_ZONE: usize = 4;

/// Sequência horizontal de módulos escuros.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Run {
    pub(crate) x: usize,
    pub(crate) y: usize,
    pub(crate) len: usize,
}

/// Matriz do QR Code: o lado em módulos e as sequências escuras de cada linha.
pub(crate) fn qr_runs(data: &str) -> Result<(usize, Vec<Run>), PdfError> {
    let code = QrCode::with_error_correction_level(data, EcLevel::M)
        .map_err(|e| PdfError::InvalidQrCode(e.to_string()))?;
    let side = code.width();
    let modules: Vec<bool> = code
        .into_colors()
        .iter()
        .map(|c| c.select(true, false))
        .collect();
    let mut runs = Vec::new();
    for (y, row) in modules.chunks(side).enumerate() {
        let mut x = 0;
        for group in row.chunk_by(|a, b| a == b) {
            if group[0] {
                let len = group.len();
                runs.push(Run { x, y, len });
            }
            x += group.len();
        }
    }
    Ok((side, runs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_sequencias_reproduzem_a_matriz() {
        let data = "https://www.sefaz.am.gov.br/nfce/consulta?p=1";
        let (side, runs) = qr_runs(data).unwrap();
        let mut modules = vec![false; side * side];
        for run in &runs {
            modules[run.y * side + run.x..][..run.len].fill(true);
        }
        let code = QrCode::with_error_correction_level(data, EcLevel::M).unwrap();
        let expected = code.into_colors();
        assert!(
            modules
                .iter()
                .zip(&expected)
                .all(|(m, c)| *m == c.select(true, false))
        );
        assert_eq!(modules.len(), expected.len());
        // Canto do marcador de posição: sete módulos escuros seguidos.
        assert_eq!(runs[0], Run { x: 0, y: 0, len: 7 });
    }

    #[test]
    fn recusa_conteudo_que_nao_cabe() {
        assert!(matches!(
            qr_runs(&"x".repeat(5000)),
            Err(PdfError::InvalidQrCode(_))
        ));
    }
}
