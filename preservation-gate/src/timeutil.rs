//! UTC time helpers: unix seconds <-> ISO-8601, from Howard Hinnant's
//! civil-date algorithms. The ledger records timestamps as ISO strings
//! ("2026-12-01T18:27:18Z" and "2026-12-01T18:04:11.944412+00:00" both
//! occur); the liveness probe must parse them without external crates.

pub fn unix_to_iso(unix: i64) -> String {
    let days = unix.div_euclid(86400);
    let secs = unix.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        y,
        m,
        d,
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

/// Parse an ISO-8601 timestamp with a Z or ±HH:MM offset, optional
/// fractional seconds. Returns unix seconds (fraction truncated).
pub fn iso_to_unix(s: &str) -> Option<i64> {
    let s = s.trim();
    let bytes = s.as_bytes();
    if bytes.len() < 20 {
        return None;
    }
    let year: i64 = s.get(0..4)?.parse().ok()?;
    if bytes[4] != b'-' {
        return None;
    }
    let month: i64 = s.get(5..7)?.parse().ok()?;
    if bytes[7] != b'-' {
        return None;
    }
    let day: i64 = s.get(8..10)?.parse().ok()?;
    if bytes[10] != b'T' && bytes[10] != b' ' {
        return None;
    }
    let hour: i64 = s.get(11..13)?.parse().ok()?;
    if bytes[13] != b':' {
        return None;
    }
    let min: i64 = s.get(14..16)?.parse().ok()?;
    if bytes[16] != b':' {
        return None;
    }
    let sec: i64 = s.get(17..19)?.parse().ok()?;
    let mut idx = 19;
    if idx < bytes.len() && bytes[idx] == b'.' {
        idx += 1;
        while idx < bytes.len() && bytes[idx].is_ascii_digit() {
            idx += 1;
        }
    }
    let offset_secs: i64 = if idx < bytes.len() && bytes[idx] == b'Z' {
        0
    } else if idx + 5 < bytes.len() + 1 && idx + 6 <= bytes.len() && (bytes[idx] == b'+' || bytes[idx] == b'-') {
        let sign = if bytes[idx] == b'-' { -1 } else { 1 };
        let oh: i64 = s.get(idx + 1..idx + 3)?.parse().ok()?;
        if bytes[idx + 3] != b':' {
            return None;
        }
        let om: i64 = s.get(idx + 4..idx + 6)?.parse().ok()?;
        sign * (oh * 3600 + om * 60)
    } else {
        return None;
    };
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || min > 59 || sec > 60 {
        return None;
    }
    let days = days_from_civil(year, month, day);
    Some(days * 86400 + hour * 3600 + min * 60 + sec - offset_secs)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_parse_known_instants() {
        // Cross-checked against `date -u -d` on this machine.
        assert_eq!(iso_to_unix("2026-12-01T00:00:00Z"), Some(1796083200));
        assert_eq!(iso_to_unix("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            iso_to_unix("2026-12-01T18:04:11.944412+00:00"),
            iso_to_unix("2026-12-01T18:04:11Z")
        );
        assert_eq!(
            iso_to_unix("2026-12-01T20:04:11+02:00"),
            iso_to_unix("2026-12-01T18:04:11Z")
        );
        assert_eq!(iso_to_unix("not a timestamp"), None);
        assert_eq!(iso_to_unix("2026-13-01T00:00:00Z"), None);
    }

    #[test]
    fn iso_roundtrip() {
        for t in [0i64, 1796083200, 1796147238, 4102444800] {
            assert_eq!(iso_to_unix(&unix_to_iso(t)), Some(t));
        }
        assert_eq!(unix_to_iso(1796083200), "2026-12-01T00:00:00Z");
    }
}
