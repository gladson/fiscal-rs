//! Formatting helpers for monetary amounts, rates, and decimal numbers.
//!
//! All functions accept raw integer representations — cents for monetary values
//! and scaled integers for rates — and return formatted `String`s suitable for
//! insertion into NF-e XML elements.

/// Escreve `value ÷ 10^scale` com `decimal_places` casas, só com inteiros.
///
/// Com menos casas do que `scale`, a metade se afasta do zero.
fn format_scaled(value: i64, scale: usize, decimal_places: usize) -> String {
    let mut digits = value.unsigned_abs();
    let kept = scale.min(decimal_places);
    if kept < scale {
        let cut = 10_u64.pow((scale - kept) as u32);
        digits = (digits + cut / 2) / cut;
    }
    let sign = if value < 0 && digits != 0 { "-" } else { "" };
    let unit = 10_u64.pow(kept as u32);
    let whole = digits / unit;
    if decimal_places == 0 {
        return format!("{sign}{whole}");
    }
    // `kept` é zero só quando `decimal_places` também é.
    let fraction = format!("{:0kept$}", digits % unit);
    format!("{sign}{whole}.{fraction:0<decimal_places$}")
}

/// Format a cents integer to a decimal string with the given number of decimal places.
///
/// A conta é feita com inteiros: não há erro de ponto flutuante em nenhum valor. Com
/// menos de 2 casas, a metade se afasta do zero.
///
/// # Examples
///
/// ```
/// use fiscal_core::format_utils::format_cents;
/// assert_eq!(format_cents(1050, 2), "10.50");
/// assert_eq!(format_cents(123456789, 10), "1234567.8900000000");
/// ```
pub fn format_cents(cents: i64, decimal_places: usize) -> String {
    format_scaled(cents, 2, decimal_places)
}

/// Format a cents integer to a decimal string with 2 decimal places.
///
/// # Examples
///
/// ```
/// use fiscal_core::format_utils::format_cents_2;
/// assert_eq!(format_cents_2(1050), "10.50");
/// assert_eq!(format_cents_2(0), "0.00");
/// ```
pub fn format_cents_2(cents: i64) -> String {
    format_cents(cents, 2)
}

/// Format a cents integer to a decimal string with 10 decimal places (for unit prices).
///
/// # Examples
///
/// ```
/// use fiscal_core::format_utils::format_cents_10;
/// assert_eq!(format_cents_10(100000), "1000.0000000000");
/// ```
pub fn format_cents_10(cents: i64) -> String {
    format_cents(cents, 10)
}

/// Format a floating-point number with `decimal_places` decimal places.
///
/// Só para quantidades e pesos, que a API recebe em `f64`. Para dinheiro e alíquota,
/// use [`format_cents`], [`format_rate`] ou [`format_rate4`].
///
/// # Examples
///
/// ```
/// use fiscal_core::format_utils::format_decimal;
/// assert_eq!(format_decimal(3.14159, 2), "3.14");
/// ```
pub fn format_decimal(value: f64, decimal_places: usize) -> String {
    format!("{value:.decimal_places$}")
}

/// Format a rate stored as hundredths of a percent to a decimal string.
///
/// For example, `1800` (= 18%) with 4 decimal places → `"18.0000"`.
///
/// # Examples
///
/// ```
/// use fiscal_core::format_utils::format_rate;
/// assert_eq!(format_rate(1800, 4), "18.0000");
/// assert_eq!(format_rate(750, 2), "7.50");
/// ```
pub fn format_rate(hundredths: i64, decimal_places: usize) -> String {
    format_scaled(hundredths, 2, decimal_places)
}

/// Format a rate (stored as hundredths) with 4 decimal places.
///
/// # Examples
///
/// ```
/// use fiscal_core::format_utils::format_rate_4;
/// assert_eq!(format_rate_4(1800), "18.0000");
/// ```
pub fn format_rate_4(hundredths: i64) -> String {
    format_rate(hundredths, 4)
}

/// Format a PIS/COFINS rate stored as `value × 10 000` to a 4-decimal string.
///
/// For example, `16500` (= 1.65%) → `"1.6500"`.
///
/// # Examples
///
/// ```
/// use fiscal_core::format_utils::format_rate4;
/// assert_eq!(format_rate4(16500), "1.6500");
/// ```
pub fn format_rate4(value: i64) -> String {
    format_scaled(value, 4, 4)
}

/// Format an optional cents value to a decimal string, returning `None` when the
/// input is `None`.
pub fn format_cents_or_none(cents: Option<i64>, decimal_places: usize) -> Option<String> {
    cents.map(|c| format_cents(c, decimal_places))
}

/// Format an optional cents value to a decimal string, defaulting to `"0.00"` (or
/// `"0.` + `n` zeros`"`) when the input is `None`.
pub fn format_cents_or_zero(cents: Option<i64>, decimal_places: usize) -> String {
    match cents {
        Some(c) => format_cents(c, decimal_places),
        None => format_cents(0, decimal_places),
    }
}

/// Format an optional `rate4` value (scaled by 10 000) to a 4-decimal string,
/// defaulting to `"0.0000"` when the input is `None`.
pub fn format_rate4_or_zero(value: Option<i64>) -> String {
    match value {
        Some(v) => format_rate4(v),
        None => "0.0000".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Em `f64`, o erro aparecia nas últimas casas a partir de 524.288,06.
    #[test]
    fn valores_grandes_com_dez_casas_sao_exatos() {
        for (cents, expected) in [
            (52_428_806, "524288.0600000000"),
            (123_456_789, "1234567.8900000000"),
            (12_345_678_901, "123456789.0100000000"),
            (99_999_999_999, "999999999.9900000000"),
            (999_999_999_999_999, "9999999999999.9900000000"),
            (-123_456_789, "-1234567.8900000000"),
            (i64::MAX, "92233720368547758.0700000000"),
            (i64::MIN, "-92233720368547758.0800000000"),
        ] {
            assert_eq!(format_cents_10(cents), expected);
        }
        assert_eq!(format_cents(i64::MAX, 2), "92233720368547758.07");
        assert_eq!(format_rate(i64::MAX, 4), "92233720368547758.0700");
        assert_eq!(format_rate4(i64::MAX), "922337203685477.5807");
    }

    #[test]
    fn casas_alem_da_escala_sao_sempre_zero() {
        for cents in [1, 10, 99, 100, 45_000_001, 123_456_789, 7_777_777_777_777] {
            let two = format_cents(cents, 2);
            for places in 3..=20 {
                let expected = format!("{two}{}", "0".repeat(places - 2));
                assert_eq!(format_cents(cents, places), expected);
            }
        }
    }

    #[test]
    fn com_menos_casas_a_metade_se_afasta_do_zero() {
        for (cents, places, expected) in [
            (114, 1, "1.1"),
            (115, 1, "1.2"), // em f64, 1,15 fica abaixo da metade e virava 1.1
            (-115, 1, "-1.2"),
            (999, 1, "10.0"),
            (49, 0, "0"),
            (50, 0, "1"),
            (-50, 0, "-1"),
            (-4, 1, "0.0"),
        ] {
            assert_eq!(format_cents(cents, places), expected, "{cents} {places}");
        }
    }

    /// A saída dos valores que já saíam certos não muda.
    #[test]
    fn igual_ao_ponto_flutuante_nos_valores_comuns() {
        let near = |center: i64| center - 5_000..center + 5_000;
        for value in near(0).chain(near(1_000_000)).chain(near(30_000_000)) {
            for places in 2..=10 {
                let float = format!("{:.places$}", value as f64 / 100.0);
                assert_eq!(format_cents(value, places), float);
                assert_eq!(format_rate(value, places), float);
            }
            assert_eq!(
                format_rate4(value),
                format!("{:.4}", value as f64 / 10_000.0)
            );
        }
    }
}
