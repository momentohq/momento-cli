use std::error::Error;
use std::num::IntErrorKind;

use chrono::NaiveDate;

/// Returns a JSON string: `@path` reads from a file, anything else is the JSON itself.
pub fn parse_to_json(s: &str) -> Result<String, String> {
    let json = match s.strip_prefix('@') {
        Some(path) => std::fs::read_to_string(path)
            .map_err(|error| format!("could not read {path}: {error}"))?,
        None => s.to_owned(),
    };
    Ok(json)
}

#[derive(Debug, Clone, Copy)]
pub struct Bounds {
    pub min: u32,
    pub max: u32,
}

pub fn parse_bounds(s: &str) -> Result<Bounds, String> {
    let (min, max) = match s.split_once("..") {
        None => (s, s),
        Some(parts) => parts,
    };
    let parse = |bound: &str| {
        bound.trim().parse::<u32>().map_err(|err| match err.kind() {
            IntErrorKind::PosOverflow => format!("'{bound}' is too large (larger than {})", u32::MAX),
            &_ => format!("'{bound}' is not a whole number; expected whole number `N` (pinned) or whole numbers `MIN..MAX`"),
        })
    };
    let bounds = Bounds {
        min: parse(min)?,
        max: parse(max)?,
    };
    if bounds.min > bounds.max {
        return Err(format!(
            "bounds are inverted: {}..{} (MIN must not exceed MAX)",
            bounds.min, bounds.max
        ));
    }
    Ok(bounds)
}

pub fn parse_positive_bounds(s: &str) -> Result<Bounds, String> {
    let bounds = parse_bounds(s)?;
    if bounds.min == 0 {
        return Err("bounds must be >0".to_string());
    }
    Ok(bounds)
}

pub fn parse_positive(s: &str) -> Result<u64, String> {
    let number = s.trim().parse::<u64>().map_err(|err| match err.kind() {
        IntErrorKind::PosOverflow => format!("'{s}' is too large"),
        &_ => format!("'{s}' is not a whole number"),
    })?;
    if number == 0 {
        return Err("must be >0".to_string());
    }
    Ok(number)
}

pub fn parse_date(s: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_err(|_| "Date must be in YYYY-MM-DD format".to_string())
}

pub fn parse_key_value<K, V>(s: &str) -> Result<(K, V), Box<dyn Error + Send + Sync + 'static>>
where
    K: std::str::FromStr,
    K::Err: Error + Send + Sync + 'static,
    V: std::str::FromStr,
    V::Err: Error + Send + Sync + 'static,
{
    let equals = s
        .find('=')
        .ok_or_else(|| format!("invalid syntax: '{s}' is not in the form KEY=VALUE"))?;
    let key = s[..equals].parse()?;
    let value = s[equals + 1..].parse()?;
    Ok((key, value))
}

// Rejects empty key name (i.e. '=VALUE').
// Wrapper so that parse_key_value stays backward compatible for Function env vars.
pub fn parse_nonempty_key_value(s: &str) -> Result<(String, String), Box<dyn Error + Send + Sync>> {
    let (key, value) = parse_key_value::<String, String>(s)?;
    if key.is_empty() {
        return Err(format!("key cannot be empty in '{s}'").into());
    }
    Ok((key, value))
}
