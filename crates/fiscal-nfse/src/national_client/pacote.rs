//! XML em GZip e Base64, como as APIs nacionais trocam documentos.

use std::io::{Read as _, Write as _};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;

/// Compacta o XML em GZip e codifica em Base64.
pub fn compactar(xml: &str) -> String {
    let mut gzip = GzEncoder::new(Vec::new(), Compression::default());
    gzip.write_all(xml.as_bytes())
        .and_then(|()| gzip.finish())
        .map(|bytes| BASE64.encode(bytes))
        .expect("gravar em memória não falha")
}

/// Desfaz [`compactar`]. Recusa um XML com mais de `limite` bytes, para que uma
/// resposta pequena não ocupe a memória toda ao ser descompactada.
///
/// O erro diz o que falhou, sem repetir o conteúdo.
pub fn descompactar(texto: &str, limite: usize) -> Result<String, &'static str> {
    let gzip = BASE64
        .decode(texto.trim())
        .map_err(|_| "o documento não está em Base64")?;
    let mut xml = Vec::new();
    GzDecoder::new(gzip.as_slice())
        .take((limite as u64).saturating_add(1))
        .read_to_end(&mut xml)
        .map_err(|_| "o documento não está em GZip")?;
    if xml.len() > limite {
        return Err("o documento descompactado excede o limite");
    }
    if xml.is_empty() {
        return Err("o documento está vazio");
    }
    String::from_utf8(xml).map_err(|_| "o documento não está em UTF-8")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ida_e_volta_preserva_o_xml() {
        let xml = "<a>ação & <b/></a>";
        let texto = compactar(xml);
        assert_eq!(descompactar(&texto, xml.len()).unwrap(), xml);
        assert_eq!(
            descompactar(&format!(" {texto}\n"), xml.len()).unwrap(),
            xml
        );
    }

    #[test]
    fn conteudo_invalido_e_recusado() {
        let bomba = compactar(&"0".repeat(1_000_000));
        assert!(bomba.len() < 5_000);
        for (texto, esperado) in [
            ("não é base64", "Base64"),
            ("YWJj", "GZip"),
            ("", "GZip"),
            (compactar("").as_str(), "vazio"),
            (bomba.as_str(), "limite"),
        ] {
            let erro = descompactar(texto, 999_999).unwrap_err();
            assert!(erro.contains(esperado), "{texto}: {erro}");
        }
    }
}
