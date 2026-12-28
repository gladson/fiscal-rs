//! Dígito verificador em módulo 11, usado no CNPJ e na chave de acesso.
//!
//! Regra da chave (Anexo IV v1.00.05, aba `RN_NFSeVia-ADN_NFSeVia`, item 4,
//! erro 1100): cada caractere vale o código ASCII menos 48; pesos de 2 a 9,
//! repetidos da direita para a esquerda; resto 0 ou 1 resulta em dígito 0 e os
//! demais em `11 - resto`. O CNPJ alfanumérico usa a mesma conta.

/// Dígito verificador de `base`, que deve conter apenas `0-9` e `A-Z`.
pub(crate) fn digito(base: &str) -> u8 {
    let soma: u32 = base
        .bytes()
        .rev()
        .zip((2..=9u32).cycle())
        .map(|(c, peso)| u32::from(c - b'0') * peso)
        .sum();
    match soma % 11 {
        0 | 1 => 0,
        resto => (11 - resto) as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::digito;

    /// O primeiro dígito do CNPJ alfanumérico de exemplo da Receita Federal,
    /// `12.ABC.345/01DE-35`, e o segundo calculado sobre o primeiro.
    #[test]
    fn converte_letras_pelo_codigo_ascii() {
        assert_eq!(digito("12ABC34501DE"), 3);
        assert_eq!(digito("12ABC34501DE3"), 5);
    }

    #[test]
    fn resto_zero_ou_um_vira_zero() {
        // Somas 11 (resto 0) e 12 (resto 1).
        assert_eq!(digito("14"), 0);
        assert_eq!(digito("6"), 0);
        // Soma 13 (resto 2).
        assert_eq!(digito("15"), 9);
    }

    #[test]
    fn pesos_recomecam_depois_do_nove() {
        // Só o nono caractere da direita é 1, e o peso dele volta a ser 2.
        assert_eq!(digito("100000000"), 9);
        assert_eq!(digito("10000000"), 2);
    }
}
