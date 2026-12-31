//! Fixed-offset fiscal date/time contracts backed by Jiff.

use core::{
    cmp::Ordering,
    fmt,
    hash::{Hash, Hasher},
    str::FromStr,
};
use jiff::{Timestamp, civil};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::FiscalError;

/// A fixed RFC3339 offset restricted to whole minutes.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct FiscalOffset(jiff::tz::Offset);

impl FiscalOffset {
    pub const UTC: Self = Self(jiff::tz::Offset::UTC);
    pub fn from_seconds(seconds: i32) -> Result<Self, String> {
        if seconds % 60 != 0 {
            return Err("offset must be an exact number of minutes".into());
        }
        Ok(Self(
            jiff::tz::Offset::from_seconds(seconds).map_err(|e| e.to_string())?,
        ))
    }
    pub fn from_hours(hours: i8) -> Result<Self, String> {
        Self::from_seconds(i32::from(hours) * 3600)
    }
    pub const fn seconds(self) -> i32 {
        self.0.seconds()
    }
    pub fn west(hours: i8) -> Result<Self, String> {
        Self::from_hours(-hours)
    }
    pub(crate) const fn as_jiff(self) -> jiff::tz::Offset {
        self.0
    }
}

impl fmt::Display for FiscalOffset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let seconds = self.seconds();
        if seconds == 0 {
            return f.write_str("Z");
        }
        let sign = if seconds < 0 { '-' } else { '+' };
        let minutes = seconds.unsigned_abs() / 60;
        write!(f, "{sign}{:02}:{:02}", minutes / 60, minutes % 60)
    }
}
impl FromStr for FiscalOffset {
    type Err = String;
    fn from_str(input: &str) -> Result<Self, Self::Err> {
        if input == "Z" || input == "+00:00" || input == "-00:00" {
            return Ok(Self::UTC);
        }
        let b = input.as_bytes();
        if b.len() != 6
            || (b[0] != b'+' && b[0] != b'-')
            || b[3] != b':'
            || !b[1..3].iter().all(u8::is_ascii_digit)
            || !b[4..6].iter().all(u8::is_ascii_digit)
        {
            return Err(format!("invalid RFC3339 offset: {input}"));
        }
        let hours = u32::from(b[1] - b'0') * 10 + u32::from(b[2] - b'0');
        let minutes = u32::from(b[4] - b'0') * 10 + u32::from(b[5] - b'0');
        if hours > 23 || minutes > 59 {
            return Err(format!("invalid RFC3339 offset: {input}"));
        }
        let seconds = (hours * 3600 + minutes * 60) as i32;
        Self::from_seconds(if b[0] == b'-' { -seconds } else { seconds })
    }
}
impl Serialize for FiscalOffset {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}
impl<'de> Deserialize<'de> for FiscalOffset {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// A civil Gregorian date in the inclusive range -9999..=9999.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct FiscalDate(civil::Date);
impl FiscalDate {
    pub fn new(year: i16, month: i8, day: i8) -> Result<Self, String> {
        Ok(Self(
            civil::Date::new(year, month, day).map_err(|e| e.to_string())?,
        ))
    }
    pub fn year(self) -> i16 {
        self.0.year()
    }
    pub fn month(self) -> i8 {
        self.0.month()
    }
    pub fn day(self) -> i8 {
        self.0.day()
    }
    pub(crate) const fn as_jiff(self) -> civil::Date {
        self.0
    }
}
impl fmt::Display for FiscalDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
impl FromStr for FiscalDate {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(civil::Date::from_str(s).map_err(|e| e.to_string())?))
    }
}
impl Serialize for FiscalDate {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}
impl<'de> Deserialize<'de> for FiscalDate {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// An RFC3339 datetime with fixed offset and nanosecond precision.
/// Equality, ordering and hashing are based on the represented instant.
#[derive(Clone, Copy, Debug)]
pub struct FiscalDateTime {
    timestamp: Timestamp,
    offset: FiscalOffset,
}
impl FiscalDateTime {
    pub fn now(offset: FiscalOffset) -> Self {
        Self {
            timestamp: Timestamp::now(),
            offset,
        }
    }
    /// Constrói um [`FiscalDateTime`] a partir de data, horário local e deslocamento fixo.
    ///
    /// # Atenção
    ///
    /// Em versões anteriores este método podia entrar em pânico quando `hour`, `minute`,
    /// `second` ou `nanosecond` estavam fora do intervalo válido, e mantém `Result<Self, String>`
    /// por compatibilidade. Prefira [`Self::try_from_local`] — que valida todos os componentes
    /// sem pânico e retorna [`FiscalError`] — para entradas não confiáveis ou externas.
    pub fn from_local(
        date: FiscalDate,
        hour: i8,
        minute: i8,
        second: i8,
        nanosecond: i32,
        offset: FiscalOffset,
    ) -> Result<Self, String> {
        Self::try_from_local(date, hour, minute, second, nanosecond, offset)
            .map_err(|e| e.to_string())
    }

    /// Constrói um [`FiscalDateTime`] validando todos os componentes de horário sem pânico.
    ///
    /// Retorna [`FiscalError::InvalidTaxData`] caso `hour` (`0..=23`), `minute` (`0..=59`),
    /// `second` (`0..=59`), `nanosecond` (`0..=999_999_999`) ou a conversão com `offset`
    /// sejam inválidos (incluindo segundos bissextos como `second == 60`).
    /// Prefira este método no lugar de [`Self::from_local`] para entradas não confiáveis.
    pub fn try_from_local(
        date: FiscalDate,
        hour: i8,
        minute: i8,
        second: i8,
        nanosecond: i32,
        offset: FiscalOffset,
    ) -> Result<Self, FiscalError> {
        if second == 60 {
            return Err(FiscalError::InvalidTaxData(
                "leap seconds are not accepted".into(),
            ));
        }
        let time = civil::Time::new(hour, minute, second, nanosecond)
            .map_err(|e| FiscalError::InvalidTaxData(format!("horário local inválido: {e}")))?;
        let local = date.as_jiff().to_datetime(time);
        let timestamp = offset
            .as_jiff()
            .to_timestamp(local)
            .map_err(|e| FiscalError::InvalidTaxData(format!("data/hora local inválida: {e}")))?;
        Ok(Self { timestamp, offset })
    }
    pub fn from_timestamp(timestamp: Timestamp, offset: FiscalOffset) -> Self {
        Self { timestamp, offset }
    }
    pub fn timestamp(self) -> Timestamp {
        self.timestamp
    }
    pub fn offset(self) -> FiscalOffset {
        self.offset
    }
    pub fn year(self) -> i16 {
        self.local().year()
    }
    pub fn month(self) -> i8 {
        self.local().month()
    }
    pub fn day(self) -> i8 {
        self.local().day()
    }
    pub fn hour(self) -> i8 {
        self.local().hour()
    }
    pub fn minute(self) -> i8 {
        self.local().minute()
    }
    pub fn second(self) -> i8 {
        self.local().second()
    }
    pub fn nanosecond(self) -> i32 {
        self.local().subsec_nanosecond()
    }
    pub fn date(self) -> FiscalDate {
        FiscalDate(self.local().date())
    }
    pub fn with_offset(self, offset: FiscalOffset) -> Self {
        Self { offset, ..self }
    }
    pub fn format_rfc3339(self) -> String {
        format!("{}{}", self.local(), self.offset)
    }
    pub fn format_seconds(self) -> String {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{}",
            self.year(),
            self.month(),
            self.day(),
            self.hour(),
            self.minute(),
            self.second(),
            self.offset
        )
    }
    fn local(self) -> civil::DateTime {
        self.offset.as_jiff().to_datetime(self.timestamp)
    }
}
impl fmt::Display for FiscalDateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_rfc3339())
    }
}
impl FromStr for FiscalDateTime {
    type Err = String;
    fn from_str(input: &str) -> Result<Self, Self::Err> {
        if input.contains(":60") {
            return Err("leap seconds are not accepted".into());
        }
        let (body, offset_text) = if let Some(body) = input.strip_suffix('Z') {
            (body, "Z")
        } else if input.len() >= 6 {
            (&input[..input.len() - 6], &input[input.len() - 6..])
        } else {
            return Err("RFC3339 datetime requires an offset".into());
        };
        let offset: FiscalOffset = offset_text.parse()?;
        let timestamp = format!("{body}{offset_text}")
            .parse::<Timestamp>()
            .map_err(|e| e.to_string())?;
        Ok(Self { timestamp, offset })
    }
}
impl PartialEq for FiscalDateTime {
    fn eq(&self, o: &Self) -> bool {
        self.timestamp == o.timestamp
    }
}
impl Eq for FiscalDateTime {}
impl PartialOrd for FiscalDateTime {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for FiscalDateTime {
    fn cmp(&self, o: &Self) -> Ordering {
        self.timestamp.cmp(&o.timestamp)
    }
}
impl Hash for FiscalDateTime {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.timestamp.hash(h)
    }
}
impl Serialize for FiscalDateTime {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.format_rfc3339())
    }
}
impl<'de> Deserialize<'de> for FiscalDateTime {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(feature = "ts")]
macro_rules! impl_ts_string {
    ($ty:ty) => {
        impl ts_rs::TS for $ty {
            type WithoutGenerics = Self;
            type OptionInnerType = Self;
            fn name(_: &ts_rs::Config) -> String {
                "string".into()
            }
            fn inline(_: &ts_rs::Config) -> String {
                "string".into()
            }
        }
    };
}
#[cfg(feature = "ts")]
impl_ts_string!(FiscalOffset);
#[cfg(feature = "ts")]
impl_ts_string!(FiscalDate);
#[cfg(feature = "ts")]
impl_ts_string!(FiscalDateTime);

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::hash_map::DefaultHasher;
    use std::hash::Hasher;
    fn dt(s: &str) -> FiscalDateTime {
        s.parse().unwrap()
    }
    #[test]
    fn preserves_rfc3339_offset_and_nanos() {
        let x = dt("2026-01-15T10:30:00.123456789-03:00");
        assert_eq!(x.format_rfc3339(), "2026-01-15T10:30:00.123456789-03:00");
        assert_eq!(x.format_seconds(), "2026-01-15T10:30:00-03:00");
        assert_eq!(
            serde_json::to_string(&x).unwrap(),
            "\"2026-01-15T10:30:00.123456789-03:00\""
        );
    }
    #[test]
    fn equality_is_by_instant() {
        assert_eq!(dt("2026-01-15T10:30:00-03:00"), dt("2026-01-15T13:30:00Z"));
    }
    #[test]
    fn ordering_and_hashing_are_by_instant() {
        let local = dt("2026-01-15T10:30:00-03:00");
        let utc = dt("2026-01-15T13:30:00Z");
        assert_eq!(local.cmp(&utc), std::cmp::Ordering::Equal);
        let mut left = DefaultHasher::new();
        let mut right = DefaultHasher::new();
        local.hash(&mut left);
        utc.hash(&mut right);
        assert_eq!(left.finish(), right.finish());
    }
    #[cfg(feature = "ts")]
    #[test]
    fn ts_contract_is_string() {
        assert_eq!(
            <FiscalDateTime as ts_rs::TS>::name(&ts_rs::Config::default()),
            "string"
        );
    }
    #[test]
    fn rejects_bad_offset_minutes_and_leap_seconds() {
        assert!("-03:60".parse::<FiscalOffset>().is_err());
        assert!(
            "2026-01-15T10:30:60-03:00"
                .parse::<FiscalDateTime>()
                .is_err()
        );
    }
    #[test]
    fn civil_date_has_jiff_range() {
        assert!(FiscalDate::new(-9999, 1, 1).is_ok());
        assert!(FiscalDate::new(9999, 12, 31).is_ok());
        assert!(FiscalDate::new(10000, 1, 1).is_err());
    }
    #[test]
    fn try_from_local_aceita_horario_valido() {
        let data = FiscalDate::new(2026, 6, 15).unwrap();
        let fuso = FiscalOffset::west(3).unwrap();
        let dt = FiscalDateTime::try_from_local(data, 14, 35, 59, 123_456_789, fuso).unwrap();
        assert_eq!(dt.format_rfc3339(), "2026-06-15T14:35:59.123456789-03:00");
        assert_eq!(
            FiscalDateTime::from_local(data, 14, 35, 59, 123_456_789, fuso).unwrap(),
            dt
        );
    }
    #[test]
    fn try_from_local_rejeita_componentes_invalidos_sem_panico() {
        let data = FiscalDate::new(2026, 6, 15).unwrap();
        let fuso = FiscalOffset::west(3).unwrap();

        let casos = [
            (-1, 0, 0, 0),
            (24, 0, 0, 0),
            (25, 10, 10, 0),
            (10, -1, 0, 0),
            (10, 60, 0, 0),
            (10, 0, -1, 0),
            (10, 0, 60, 0),
            (10, 0, 61, 0),
            (10, 0, 0, -1),
            (10, 0, 0, 1_000_000_000),
        ];

        for (hora, minuto, segundo, nano) in casos {
            let err = FiscalDateTime::try_from_local(data, hora, minuto, segundo, nano, fuso)
                .expect_err("horário fora da faixa deve retornar erro");
            assert!(
                matches!(err, FiscalError::InvalidTaxData(_)),
                "esperado InvalidTaxData para ({hora}, {minuto}, {segundo}, {nano}), veio {err:?}"
            );
            assert!(
                FiscalDateTime::from_local(data, hora, minuto, segundo, nano, fuso).is_err(),
                "from_local também não deve entrar em pânico para ({hora}, {minuto}, {segundo}, {nano})"
            );
        }
    }
}
