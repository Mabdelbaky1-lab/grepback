//! Days without a clock library. Seconds since 1970, always in UTC.

pub const DAY: i64 = 86_400;

/// The time of this computer.
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Year, month and day ("days_from_civil" and back, the well-known public-domain method by Howard Hinnant).
pub fn civil(seconds: i64) -> (i64, u32, u32) {
    let z = seconds.div_euclid(DAY) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (month <= 2) as i64, month as u32, (doy - (153 * mp + 2) / 5 + 1) as u32)
}
pub fn seconds(year: i64, month: u32, day: u32) -> i64 {
    let y = year - (month <= 2) as i64;
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (month as i64 + 9) % 12;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + (153 * mp + 2) / 5 + day as i64 - 1;
    (era * 146_097 + doe - 719_468) * DAY
}
/// `2026-12-28`
pub fn text(s: i64) -> String {
    let (y, m, d) = civil(s);
    format!("{y:04}-{m:02}-{d:02}")
}
/// `2026-12-28`, `2026-12` or `2026`.
pub fn parse(s: &str) -> Option<i64> {
    let mut p = s.split('-');
    let year = p.next().filter(|y| y.len() == 4)?.parse().ok()?;
    let month = p.next().map_or(Some(1), |m| m.parse().ok()).filter(|m| (1..=12).contains(m))?;
    let day = p.next().map_or(Some(1), |d| d.parse().ok()).filter(|d| (1..=31).contains(d))?;
    let t = seconds(year, month, day);
    (p.next().is_none() && civil(t).2 == day).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn days() {
        assert_eq!(text(0), "1970-01-01");
        assert_eq!(text(-1), "1969-12-31");
        assert_eq!(text(1_798_416_000), "2026-12-28");
        assert_eq!(parse("2026-12-28"), Some(1_798_416_000));
        assert_eq!(parse("2026-02-30"), None);
        for d in (-800_000..800_000).step_by(37) {
            let (y, m, day) = civil(d * DAY);
            assert_eq!(seconds(y, m, day), d * DAY);
        }
    }
}
