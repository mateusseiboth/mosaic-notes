//! Datas do front matter: ISO 8601 em UTC ("2026-12-07T13:30:00Z") ↔
//! segundos Unix. Lê também fuso explícito ("-04:00"), espaço no lugar do
//! "T" e só a data.

/// Segundos Unix → "AAAA-MM-DDTHH:MM:SSZ".
pub fn format_iso(secs: i64) -> String {
    let (year, month, day) = civil_from_days(secs.div_euclid(DAY));
    let rest = secs.rem_euclid(DAY);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// "AAAA-MM-DD[THH:MM[:SS]][Z|±HH:MM]" → segundos Unix. Sem fuso: UTC.
pub fn parse_iso(text: &str) -> Option<i64> {
    let text = text.trim();
    let (date, time) = text.split_once(['T', ' ']).unwrap_or((text, ""));
    let days = parse_date(date)?;
    if time.is_empty() {
        return Some(days * DAY);
    }
    let (clock, offset) = split_zone(time)?;
    Some(days * DAY + parse_clock(clock)? - offset)
}

const DAY: i64 = 86_400;

/// Dias desde 1970-01-01 → (ano, mês, dia). Algoritmo de Howard Hinnant.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// (ano, mês, dia) → dias desde 1970-01-01.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// "AAAA-MM-DD" → dias desde 1970-01-01, se a data existe.
fn parse_date(text: &str) -> Option<i64> {
    let mut parts = text.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: i64 = parts.next()?.parse().ok()?;
    let day: i64 = parts.next()?.parse().ok()?;
    let valid = parts.next().is_none() && (1..=12).contains(&month) && (1..=days_in_month(year, month)).contains(&day);
    valid.then(|| days_from_civil(year, month, day))
}

/// "HH:MM[:SS]" → segundos do dia.
fn parse_clock(text: &str) -> Option<i64> {
    let mut parts = text.split(':');
    let hour: i64 = parts.next()?.parse().ok()?;
    let minute: i64 = parts.next()?.parse().ok()?;
    let second: i64 = parts.next().map_or(Some(0), |s| s.parse().ok())?;
    let valid = parts.next().is_none() && hour < 24 && minute < 60 && second < 60;
    valid.then_some(hour * 3600 + minute * 60 + second)
}

/// Separa o fuso do horário: "13:30:00Z" → ("13:30:00", 0);
/// "09:30-04:00" → ("09:30", -14400). Sem fuso: UTC.
fn split_zone(text: &str) -> Option<(&str, i64)> {
    if let Some(clock) = text.strip_suffix('Z') {
        return Some((clock, 0));
    }
    let Some(at) = text.rfind(['+', '-']) else {
        return Some((text, 0));
    };
    let sign = if text[at..].starts_with('-') { -1 } else { 1 };
    let offset = parse_clock(&text[at + 1..])?;
    Some((&text[..at], sign * offset))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_iso_writes_utc() {
        assert_eq!(format_iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_iso(1_796_650_200), "2026-12-07T13:30:00Z");
        assert_eq!(format_iso(951_782_400), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn parse_iso_reads_what_format_iso_writes() {
        for secs in [0, 951_782_400, 1_796_650_200, 4_102_444_799] {
            assert_eq!(parse_iso(&format_iso(secs)), Some(secs));
        }
    }

    #[test]
    fn parse_iso_accepts_offsets_spaces_and_dates() {
        assert_eq!(parse_iso("2026-12-07T09:30:00-04:00"), Some(1_796_650_200));
        assert_eq!(parse_iso("2026-12-07T17:00:00+03:30"), Some(1_796_650_200));
        assert_eq!(parse_iso("2026-12-07 13:30:00"), Some(1_796_650_200));
        assert_eq!(parse_iso("2026-12-07T13:30"), Some(1_796_650_200));
        assert_eq!(parse_iso("2026-12-07"), Some(1_796_601_600));
        assert_eq!(parse_iso(" 2026-12-07T13:30:00Z "), Some(1_796_650_200));
    }

    #[test]
    fn parse_iso_rejects_garbage() {
        assert_eq!(parse_iso(""), None);
        assert_eq!(parse_iso("ontem"), None);
        assert_eq!(parse_iso("2026-13-01"), None);
        assert_eq!(parse_iso("2026-02-30"), None);
        assert_eq!(parse_iso("2026-12-07T25:00:00Z"), None);
        assert_eq!(parse_iso("2026-12-07T10:00:00X"), None);
    }
}
