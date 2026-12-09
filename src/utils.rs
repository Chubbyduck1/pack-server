use chrono::{DateTime, Utc};
use serde_json::Value;

pub fn first_str<'a>(r: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter().find_map(|k| r[*k].as_str()).unwrap_or("?")
}

pub fn record_time(r: &Value) -> Option<DateTime<Utc>> {
    Some(
        DateTime::parse_from_rfc3339(r["time"].as_str()?)
            .ok()?
            .to_utc(),
    )
}

pub fn format_bytes(n: &u64) -> String {
    let n = *n;
    if n < 1024 {
        return format!("{n} bytes");
    }
    let mut v = n as f64;
    let mut unit = "";
    for u in ["KiB", "MiB", "GiB", "TiB", "PiB", "EiB"] {
        v /= 1024.0;
        unit = u;
        if v < 1024.0 {
            break;
        }
    }
    format!("{v:.2} {unit} ({n} bytes)")
}