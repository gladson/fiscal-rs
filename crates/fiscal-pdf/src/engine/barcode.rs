//! Code 128 vetorial, para a chave de acesso.

use crate::PdfError;

/// Larguras das barras e dos espaços de cada símbolo. O índice é o valor do símbolo.
const SYMBOLS: [&str; 106] = [
    "212222", "222122", "222221", "121223", "121322", "131222", "122213", "122312", "132212",
    "221213", "221312", "231212", "112232", "122132", "122231", "113222", "123122", "123221",
    "223211", "221132", "221231", "213212", "223112", "312131", "311222", "321122", "321221",
    "312212", "322112", "322211", "212123", "212321", "232121", "111323", "131123", "131321",
    "112313", "132113", "132311", "211313", "231113", "231311", "112133", "112331", "132131",
    "113123", "113321", "133121", "313121", "211331", "231131", "213113", "213311", "213131",
    "311123", "311321", "331121", "312113", "312311", "332111", "314111", "221411", "431111",
    "111224", "111422", "121124", "121421", "141122", "141221", "112214", "112412", "122114",
    "122411", "142112", "142211", "241211", "221114", "413111", "241112", "134111", "111242",
    "121142", "121241", "114212", "124112", "124211", "411212", "421112", "421211", "212141",
    "214121", "412121", "111143", "111341", "131141", "114113", "114311", "411113", "411311",
    "113141", "114131", "311141", "411131", "211412", "211214", "211232",
];
const STOP: &str = "2331112";
const TO_CODE_C: u8 = 99;
const TO_CODE_B: u8 = 100;
const START_B: u8 = 104;
const START_C: u8 = 105;

/// Margem clara de cada lado, em módulos.
pub(crate) const QUIET_ZONE: u16 = 10;

/// Larguras em módulos, começando por uma barra e alternando com espaços.
///
/// Usa o conjunto C, com dois dígitos por símbolo, e passa para o B só onde há letra,
/// como nas chaves com CNPJ alfanumérico.
pub(crate) fn code128(text: &str) -> Result<Vec<u16>, PdfError> {
    let mut widths: Vec<u16> = Vec::new();
    for value in symbols(text)? {
        widths.extend(modules(SYMBOLS[usize::from(value)]));
    }
    widths.extend(modules(STOP));
    Ok(widths)
}

fn modules(pattern: &str) -> impl Iterator<Item = u16> + '_ {
    pattern.bytes().map(|b| u16::from(b - b'0'))
}

/// Valores dos símbolos, do início ao dígito de controle.
fn symbols(text: &str) -> Result<Vec<u8>, PdfError> {
    let bytes = text.as_bytes();
    if bytes.is_empty() || !bytes.iter().all(|b| (b' '..=b'~').contains(b)) {
        return Err(PdfError::InvalidBarcode(text.to_owned()));
    }
    let digits_at = |i: usize| bytes[i..].iter().take_while(|b| b.is_ascii_digit()).count();

    let run = digits_at(0);
    let mut in_c = run >= 4 || (run == bytes.len() && run % 2 == 0);
    let mut values = vec![if in_c { START_C } else { START_B }];
    let mut i = 0;
    while i < bytes.len() {
        let run = digits_at(i);
        if in_c && run >= 2 {
            values.push((bytes[i] - b'0') * 10 + bytes[i + 1] - b'0');
            i += 2;
        } else if in_c {
            values.push(TO_CODE_B);
            in_c = false;
        } else if run >= 4 && run % 2 == 0 {
            values.push(TO_CODE_C);
            in_c = true;
        } else {
            values.push(bytes[i] - b' ');
            i += 1;
        }
    }
    let sum: usize = (0..)
        .zip(&values)
        .map(|(position, v): (usize, _)| position.max(1) * usize::from(*v))
        .sum();
    values.push((sum % 103) as u8);
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chave_numerica_usa_so_o_conjunto_c() {
        let key = "35270312345678000199550010000001231000001234";
        let values = symbols(key).unwrap();
        // Início, 22 pares e dígito de controle.
        assert_eq!(values.len(), 24);
        assert_eq!(values[0], START_C);
        let pairs: String = values[1..23].iter().map(|v| format!("{v:02}")).collect();
        assert_eq!(pairs, key);
        let widths = code128(key).unwrap();
        assert_eq!(widths.iter().sum::<u16>(), 24 * 11 + 13);
    }

    /// Exemplos com o dígito de controle conhecido.
    #[test]
    fn digito_de_controle() {
        // 105 + 1*12 + 2*34 + 3*56 = 353; 353 mod 103 = 44.
        assert_eq!(symbols("123456").unwrap(), [START_C, 12, 34, 56, 44]);
        // 104 + 1*33 + 2*34 + 3*35 = 310; 310 mod 103 = 1.
        assert_eq!(symbols("ABC").unwrap(), [START_B, 33, 34, 35, 1]);
    }

    #[test]
    fn chave_com_cnpj_alfanumerico_alterna_os_conjuntos() {
        let values = symbols("352703AB12345678").unwrap();
        assert_eq!(
            values[..values.len() - 1],
            [
                START_C, 35, 27, 3, TO_CODE_B, 33, 34, TO_CODE_C, 12, 34, 56, 78
            ]
        );
        // Sequência ímpar de dígitos: o primeiro sai no conjunto B.
        let values = symbols("A12345").unwrap();
        assert_eq!(
            values[..values.len() - 1],
            [START_B, 33, 17, TO_CODE_C, 23, 45]
        );
    }

    #[test]
    fn recusa_texto_vazio_ou_fora_do_ascii() {
        assert!(code128("").is_err());
        assert!(code128("ação").is_err());
    }
}
