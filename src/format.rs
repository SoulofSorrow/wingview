//! Numbers as a German reader expects them. The game may send values that are not finite.

/// Shown where the game sends no value.
pub const NO_DATA: &str = "\u{2013}";

/// The game sends huge numbers when there is nothing below the ship.
const ALTITUDE_LIMIT: f32 = 1_000_000.0;

/// Clamps to 0..=1; anything that is not finite counts as empty.
pub fn ratio(value: f32) -> f32 {
    if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 }
}

/// Share of the maximum. Without a usable maximum there is no share.
pub fn share(current: f32, max: f32) -> Option<f32> {
    (max.is_finite() && max > 0.0 && current.is_finite()).then(|| ratio(current / max))
}

/// An altitude, unless the game reports that there is no ground.
pub fn altitude(value: f32) -> Option<f32> {
    (value.is_finite() && value.abs() < ALTITUDE_LIMIT).then_some(value)
}

/// A whole number with dots between the thousands.
pub fn whole(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if value < 0 {
        text.push('-');
    }
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push('.');
        }
        text.push(digit);
    }
    text
}

/// A number with `decimals` places and a decimal comma.
pub fn decimal(value: f64, decimals: usize) -> String {
    if !value.is_finite() {
        return NO_DATA.to_owned();
    }
    let rounded = format!("{value:.decimals$}");
    let (whole_part, fraction) = rounded.split_once('.').unwrap_or((&rounded, ""));
    let negative = whole_part.starts_with('-') && rounded.bytes().any(|byte| (b'1'..=b'9').contains(&byte));
    let grouped = whole_part
        .trim_start_matches('-')
        .parse::<i64>()
        .map_or_else(|_| whole_part.trim_start_matches('-').to_owned(), whole);
    let sign = if negative { "-" } else { "" };
    if fraction.is_empty() { format!("{sign}{grouped}") } else { format!("{sign}{grouped},{fraction}") }
}

/// A share as a whole percentage.
pub fn percent(share: f32) -> String {
    format!("{:.0} %", ratio(share) * 100.0)
}

/// A distance as number and unit, in steps that stay readable at a glance.
pub fn distance(meters: f64) -> (String, &'static str) {
    if !meters.is_finite() {
        return (NO_DATA.to_owned(), "");
    }
    match meters.abs() {
        size if size < 10_000.0 => (decimal(meters, 0), "m"),
        size if size < 1_000_000.0 => (decimal(meters / 1e3, 1), "km"),
        size if size < 1e9 => (decimal(meters / 1e3, 0), "km"),
        _ => (decimal(meters / 1e9, 2), "Mio. km"),
    }
}

/// A time span as `m:ss` or `h:mm:ss`. A negative one counts as over.
pub fn duration(seconds: f64) -> String {
    if !seconds.is_finite() {
        return NO_DATA.to_owned();
    }
    let total = seconds.max(0.0).round() as u64;
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

/// The time of day of a Unix time, in UTC.
pub fn clock(unix_ms: i64) -> String {
    let minutes = unix_ms.div_euclid(60_000).rem_euclid(1440);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_use_german_separators() {
        assert_eq!(whole(0), "0");
        assert_eq!(whole(999), "999");
        assert_eq!(whole(1_234_567), "1.234.567");
        assert_eq!(whole(-1_000), "-1.000");
        assert_eq!(whole(i64::MIN), "-9.223.372.036.854.775.808");
        assert_eq!(decimal(8697.4, 0), "8.697");
        assert_eq!(decimal(-0.52, 1), "-0,5");
        assert_eq!(decimal(-0.01, 1), "0,0");
        assert_eq!(decimal(-0.4, 0), "0");
    }

    #[test]
    fn unusable_values_never_reach_the_screen() {
        assert_eq!(decimal(f64::NAN, 1), NO_DATA);
        assert_eq!(distance(f64::INFINITY).0, NO_DATA);
        assert_eq!(duration(f64::NAN), NO_DATA);
        assert_eq!(ratio(f32::NAN), 0.0);
        assert_eq!(ratio(7.0), 1.0);
        assert_eq!(share(5.0, 0.0), None);
        assert_eq!(altitude(f32::MAX), None);
        assert_eq!(altitude(-12.0), Some(-12.0));
    }

    #[test]
    fn distances_change_their_unit() {
        assert_eq!(distance(950.0), ("950".to_owned(), "m"));
        assert_eq!(distance(12_340.0), ("12,3".to_owned(), "km"));
        assert_eq!(distance(42_000_000.0), ("42.000".to_owned(), "km"));
        assert_eq!(distance(2.5e10), ("25,00".to_owned(), "Mio. km"));
    }

    #[test]
    fn times_are_padded() {
        assert_eq!(duration(65.0), "1:05");
        assert_eq!(duration(3_725.0), "1:02:05");
        assert_eq!(duration(-3.0), "0:00");
        assert_eq!(clock(1_000 * (3_600 * 25 + 60 * 7)), "01:07");
        assert_eq!(clock(-60_000), "23:59");
    }
}
