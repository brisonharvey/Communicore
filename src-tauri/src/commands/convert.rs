use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use chrono::{DateTime, Local, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnitDimension {
    Temp,
    Length,
    Weight,
    Volume,
    Data,
    Speed,
    Area,
}

#[derive(Debug, Clone, Copy)]
struct UnitDef {
    canonical: &'static str,
    dimension: UnitDimension,
    /// Factor to convert 1 unit into base unit (m, g, l, B, m/s, sqm). Unused for Temp.
    to_base: f64,
}

fn resolve_unit(raw: &str) -> Option<UnitDef> {
    let key = raw.trim().to_ascii_lowercase().replace('°', "");
    match key.as_str() {
        // Temperature
        "c" | "celsius" | "centigrade" => Some(UnitDef { canonical: "°C", dimension: UnitDimension::Temp, to_base: 0.0 }),
        "f" | "fahrenheit" => Some(UnitDef { canonical: "°F", dimension: UnitDimension::Temp, to_base: 1.0 }),
        "k" | "kelvin" => Some(UnitDef { canonical: "K", dimension: UnitDimension::Temp, to_base: 2.0 }),

        // Length (base: meter)
        "mm" | "millimeter" | "millimeters" => Some(UnitDef { canonical: "mm", dimension: UnitDimension::Length, to_base: 0.001 }),
        "cm" | "centimeter" | "centimeters" => Some(UnitDef { canonical: "cm", dimension: UnitDimension::Length, to_base: 0.01 }),
        "m" | "meter" | "meters" => Some(UnitDef { canonical: "m", dimension: UnitDimension::Length, to_base: 1.0 }),
        "km" | "kilometer" | "kilometers" => Some(UnitDef { canonical: "km", dimension: UnitDimension::Length, to_base: 1000.0 }),
        "in" | "inch" | "inches" => Some(UnitDef { canonical: "in", dimension: UnitDimension::Length, to_base: 0.0254 }),
        "ft" | "foot" | "feet" => Some(UnitDef { canonical: "ft", dimension: UnitDimension::Length, to_base: 0.3048 }),
        "yd" | "yard" | "yards" => Some(UnitDef { canonical: "yd", dimension: UnitDimension::Length, to_base: 0.9144 }),
        "mi" | "mile" | "miles" => Some(UnitDef { canonical: "mi", dimension: UnitDimension::Length, to_base: 1609.344 }),

        // Weight (base: gram)
        "mg" | "milligram" | "milligrams" => Some(UnitDef { canonical: "mg", dimension: UnitDimension::Weight, to_base: 0.001 }),
        "g" | "gram" | "grams" => Some(UnitDef { canonical: "g", dimension: UnitDimension::Weight, to_base: 1.0 }),
        "kg" | "kilogram" | "kilograms" | "kilo" | "kilos" => Some(UnitDef { canonical: "kg", dimension: UnitDimension::Weight, to_base: 1000.0 }),
        "oz" | "ounce" | "ounces" => Some(UnitDef { canonical: "oz", dimension: UnitDimension::Weight, to_base: 28.349523125 }),
        "lb" | "lbs" | "pound" | "pounds" => Some(UnitDef { canonical: "lb", dimension: UnitDimension::Weight, to_base: 453.59237 }),
        "st" | "stone" | "stones" => Some(UnitDef { canonical: "st", dimension: UnitDimension::Weight, to_base: 6350.29318 }),

        // Volume (base: liter)
        "ml" | "milliliter" | "milliliters" => Some(UnitDef { canonical: "mL", dimension: UnitDimension::Volume, to_base: 0.001 }),
        "l" | "liter" | "liters" | "litre" | "litres" => Some(UnitDef { canonical: "L", dimension: UnitDimension::Volume, to_base: 1.0 }),
        "tsp" | "teaspoon" | "teaspoons" => Some(UnitDef { canonical: "tsp", dimension: UnitDimension::Volume, to_base: 0.00492892159375 }),
        "tbsp" | "tablespoon" | "tablespoons" => Some(UnitDef { canonical: "tbsp", dimension: UnitDimension::Volume, to_base: 0.01478676478125 }),
        "floz" | "fl_oz" => Some(UnitDef { canonical: "fl oz", dimension: UnitDimension::Volume, to_base: 0.0295735295625 }),
        "cup" | "cups" => Some(UnitDef { canonical: "cups", dimension: UnitDimension::Volume, to_base: 0.2365882365 }),
        "pt" | "pint" | "pints" => Some(UnitDef { canonical: "pt", dimension: UnitDimension::Volume, to_base: 0.473176473 }),
        "qt" | "quart" | "quarts" => Some(UnitDef { canonical: "qt", dimension: UnitDimension::Volume, to_base: 0.946352946 }),
        "gal" | "gallon" | "gallons" => Some(UnitDef { canonical: "gal", dimension: UnitDimension::Volume, to_base: 3.785411784 }),

        // Data (base: byte)
        "b" | "byte" | "bytes" => Some(UnitDef { canonical: "B", dimension: UnitDimension::Data, to_base: 1.0 }),
        "kb" => Some(UnitDef { canonical: "KB", dimension: UnitDimension::Data, to_base: 1_000.0 }),
        "mb" => Some(UnitDef { canonical: "MB", dimension: UnitDimension::Data, to_base: 1_000_000.0 }),
        "gb" => Some(UnitDef { canonical: "GB", dimension: UnitDimension::Data, to_base: 1_000_000_000.0 }),
        "tb" => Some(UnitDef { canonical: "TB", dimension: UnitDimension::Data, to_base: 1_000_000_000_000.0 }),
        "kib" => Some(UnitDef { canonical: "KiB", dimension: UnitDimension::Data, to_base: 1024.0 }),
        "mib" => Some(UnitDef { canonical: "MiB", dimension: UnitDimension::Data, to_base: 1_048_576.0 }),
        "gib" => Some(UnitDef { canonical: "GiB", dimension: UnitDimension::Data, to_base: 1_073_741_824.0 }),
        "tib" => Some(UnitDef { canonical: "TiB", dimension: UnitDimension::Data, to_base: 1_099_511_627_776.0 }),

        // Speed (base: m/s)
        "mps" | "m/s" => Some(UnitDef { canonical: "m/s", dimension: UnitDimension::Speed, to_base: 1.0 }),
        "kmh" | "kph" | "km/h" => Some(UnitDef { canonical: "km/h", dimension: UnitDimension::Speed, to_base: 1.0 / 3.6 }),
        "mph" => Some(UnitDef { canonical: "mph", dimension: UnitDimension::Speed, to_base: 0.44704 }),
        "kt" | "kts" | "knot" | "knots" => Some(UnitDef { canonical: "knots", dimension: UnitDimension::Speed, to_base: 0.514444 }),

        // Area (base: sq meter)
        "sqm" | "m2" => Some(UnitDef { canonical: "m²", dimension: UnitDimension::Area, to_base: 1.0 }),
        "sqft" | "ft2" => Some(UnitDef { canonical: "ft²", dimension: UnitDimension::Area, to_base: 0.09290304 }),
        "acre" | "acres" => Some(UnitDef { canonical: "acres", dimension: UnitDimension::Area, to_base: 4046.8564224 }),
        "ha" | "hectare" | "hectares" => Some(UnitDef { canonical: "ha", dimension: UnitDimension::Area, to_base: 10_000.0 }),

        _ => None,
    }
}

fn convert_temp(val: f64, from: f64, to: f64) -> f64 {
    let c = match from as i32 {
        0 => val,
        1 => (val - 32.0) * 5.0 / 9.0,
        _ => val - 273.15,
    };
    match to as i32 {
        0 => c,
        1 => c * 9.0 / 5.0 + 32.0,
        _ => c + 273.15,
    }
}

fn format_num(v: f64) -> String {
    if !v.is_finite() {
        return v.to_string();
    }
    if v != 0.0 && v.abs() < 0.0001 {
        let s = format!("{v:.8}");
        return s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    let rounded = (v * 10_000.0).round() / 10_000.0;
    if (rounded - rounded.round()).abs() < 1e-9 && rounded.abs() < 1e12 {
        format!("{}", rounded.round() as i64)
    } else {
        let s = format!("{rounded:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn split_number_and_unit(token: &str) -> Option<(f64, String)> {
    let t = token.trim();
    let idx = t
        .char_indices()
        .find(|&(i, c)| !(c.is_ascii_digit() || c == '.' || (i == 0 && (c == '-' || c == '+'))))
        .map(|(i, _)| i)?;
    if idx == 0 {
        return None;
    }
    let num: f64 = t[..idx].parse().ok()?;
    let unit = t[idx..].trim().to_string();
    if unit.is_empty() {
        None
    } else {
        Some((num, unit))
    }
}

fn try_unit_conversion(query: &str) -> Option<LauncherItem> {
    let normalized = query
        .trim()
        .to_ascii_lowercase()
        .replace("fl oz", "floz")
        .replace("sq ft", "sqft")
        .replace("sq m", "sqm");
    let tokens: Vec<&str> = normalized.split_whitespace().collect();

    let (val, from_raw, to_raw) = match tokens.as_slice() {
        // `72 F to C` / `10 km in miles` / `5 lb -> kg`
        [num_s, from_s, sep, to_s]
            if matches!(sep.to_ascii_lowercase().as_str(), "to" | "in" | "->" | "=>") =>
        {
            let val: f64 = num_s.replace(',', "").parse().ok()?;
            (val, (*from_s).to_string(), (*to_s).to_string())
        }
        // `72F to C` / `10km in mi`
        [combined, sep, to_s]
            if matches!(sep.to_ascii_lowercase().as_str(), "to" | "in" | "->" | "=>") =>
        {
            let (val, from_s) = split_number_and_unit(combined)?;
            (val, from_s, (*to_s).to_string())
        }
        _ => return None,
    };

    let from = resolve_unit(&from_raw)?;
    let to = resolve_unit(&to_raw)?;
    if from.dimension != to.dimension || from.canonical == to.canonical {
        return None;
    }

    let result = if from.dimension == UnitDimension::Temp {
        convert_temp(val, from.to_base, to.to_base)
    } else {
        (val * from.to_base) / to.to_base
    };

    let formatted = format_num(result);
    let display = format!("{formatted} {}", to.canonical);
    let subtitle = format!("{} {} = {display} · ↵ Copy", format_num(val), from.canonical);

    Some(LauncherItem {
        id: format!("convert:unit:{}:{}:{}", val, from.canonical, to.canonical),
        category: LauncherCategory::Convert,
        title: display,
        subtitle: Some(subtitle),
        icon: None,
        score: 970,
        requires_confirm: None,
        action: LauncherAction {
            action_type: LauncherActionType::Copy,
            payload: formatted,
        },
    })
}

#[derive(Debug, Clone, Copy)]
enum ResolvedTz {
    Iana(Tz),
    Fixed(chrono::FixedOffset, &'static str),
}

impl ResolvedTz {
    fn id_name(self) -> &'static str {
        match self {
            Self::Iana(tz) => tz.name(),
            Self::Fixed(_, code) => code,
        }
    }

    fn format_now(self) -> (String, String) {
        match self {
            Self::Iana(tz) => {
                let dt = Utc::now().with_timezone(&tz);
                (
                    dt.format("%I:%M %p %Z").to_string(),
                    dt.format("%A, %b %d, %Y").to_string(),
                )
            }
            Self::Fixed(off, code) => {
                let dt = Utc::now().with_timezone(&off);
                (
                    format!("{} {code}", dt.format("%I:%M %p")),
                    dt.format("%A, %b %d, %Y").to_string(),
                )
            }
        }
    }

    fn date_today(self) -> chrono::NaiveDate {
        match self {
            Self::Iana(tz) => Utc::now().with_timezone(&tz).date_naive(),
            Self::Fixed(off, _) => Utc::now().with_timezone(&off).date_naive(),
        }
    }

    fn to_utc(self, naive: chrono::NaiveDateTime) -> Option<DateTime<Utc>> {
        match self {
            Self::Iana(tz) => tz.from_local_datetime(&naive).earliest().map(|d| d.with_timezone(&Utc)),
            Self::Fixed(off, _) => off.from_local_datetime(&naive).earliest().map(|d| d.with_timezone(&Utc)),
        }
    }

    fn format_from_utc(self, utc: DateTime<Utc>) -> (String, chrono::NaiveDate) {
        match self {
            Self::Iana(tz) => {
                let dt = utc.with_timezone(&tz);
                (dt.format("%I:%M %p %Z").to_string(), dt.date_naive())
            }
            Self::Fixed(off, code) => {
                let dt = utc.with_timezone(&off);
                (format!("{} {code}", dt.format("%I:%M %p")), dt.date_naive())
            }
        }
    }
}

fn fixed_hours(hours: i32, code: &'static str, label: &'static str) -> Option<(ResolvedTz, &'static str)> {
    chrono::FixedOffset::east_opt(hours * 3600).map(|off| (ResolvedTz::Fixed(off, code), label))
}

fn resolve_tz(raw: &str) -> Option<(ResolvedTz, &'static str)> {
    let key = raw.trim().to_ascii_lowercase();
    match key.as_str() {
        "utc" | "gmt" | "z" => Some((ResolvedTz::Iana(chrono_tz::UTC), "UTC")),
        // Fixed-offset standard/daylight abbreviations (do not shift with DST)
        "est" => fixed_hours(-5, "EST", "Eastern Standard (UTC-5)"),
        "edt" => fixed_hours(-4, "EDT", "Eastern Daylight (UTC-4)"),
        "cst" => fixed_hours(-6, "CST", "Central Standard (UTC-6)"),
        "cdt" => fixed_hours(-5, "CDT", "Central Daylight (UTC-5)"),
        "mst" => fixed_hours(-7, "MST", "Mountain Standard (UTC-7)"),
        "mdt" => fixed_hours(-6, "MDT", "Mountain Daylight (UTC-6)"),
        "pst" => fixed_hours(-8, "PST", "Pacific Standard (UTC-8)"),
        "pdt" => fixed_hours(-7, "PDT", "Pacific Daylight (UTC-7)"),
        "cet" => fixed_hours(1, "CET", "Central European (UTC+1)"),
        "cest" => fixed_hours(2, "CEST", "Central European Summer (UTC+2)"),
        "bst" => fixed_hours(1, "BST", "British Summer (UTC+1)"),
        // DST-observing regional names & cities
        "et" | "eastern" | "new york" | "nyc" | "orlando" | "miami" | "boston" | "atlanta" | "toronto" => {
            Some((ResolvedTz::Iana(chrono_tz::America::New_York), "Eastern (ET)"))
        }
        "ct" | "central" | "chicago" | "dallas" | "houston" | "austin" => {
            Some((ResolvedTz::Iana(chrono_tz::America::Chicago), "Central (CT)"))
        }
        "mt" | "mountain" | "denver" | "salt lake" => {
            Some((ResolvedTz::Iana(chrono_tz::America::Denver), "Mountain (MT)"))
        }
        "phoenix" | "az" | "arizona" => Some((ResolvedTz::Iana(chrono_tz::America::Phoenix), "Arizona (MST)")),
        "pt" | "pacific" | "la" | "los angeles" | "sf" | "san francisco" | "seattle" | "vancouver" => {
            Some((ResolvedTz::Iana(chrono_tz::America::Los_Angeles), "Pacific (PT)"))
        }
        "akst" | "akdt" | "alaska" | "anchorage" => Some((ResolvedTz::Iana(chrono_tz::America::Anchorage), "Alaska (AKT)")),
        "hst" | "hawaii" | "honolulu" => Some((ResolvedTz::Iana(chrono_tz::Pacific::Honolulu), "Hawaii (HST)")),
        "london" | "uk" => Some((ResolvedTz::Iana(chrono_tz::Europe::London), "London")),
        "paris" | "berlin" | "madrid" | "rome" | "amsterdam" | "zurich" => {
            Some((ResolvedTz::Iana(chrono_tz::Europe::Paris), "Central Europe"))
        }
        "dubai" | "gst" => Some((ResolvedTz::Iana(chrono_tz::Asia::Dubai), "Dubai")),
        "india" | "ist" | "mumbai" | "delhi" | "bangalore" => Some((ResolvedTz::Iana(chrono_tz::Asia::Kolkata), "India (IST)")),
        "singapore" | "sgt" | "hong kong" | "hkt" | "beijing" | "shanghai" => {
            Some((ResolvedTz::Iana(chrono_tz::Asia::Singapore), "Singapore / HK"))
        }
        "tokyo" | "jst" | "japan" | "osaka" => Some((ResolvedTz::Iana(chrono_tz::Asia::Tokyo), "Tokyo (JST)")),
        "seoul" | "kst" | "korea" => Some((ResolvedTz::Iana(chrono_tz::Asia::Seoul), "Seoul (KST)")),
        "sydney" | "aest" | "aedt" | "melbourne" => Some((ResolvedTz::Iana(chrono_tz::Australia::Sydney), "Sydney")),
        "auckland" | "nzst" | "nzdt" => Some((ResolvedTz::Iana(chrono_tz::Pacific::Auckland), "Auckland")),
        _ => raw.trim().parse::<Tz>().ok().map(|tz| (ResolvedTz::Iana(tz), "")),
    }
}

fn parse_clock_time(raw: &str) -> Option<NaiveTime> {
    let clean = raw.trim().to_ascii_lowercase();
    let (time_part, ampm) = if let Some(rest) = clean.strip_suffix("am") {
        (rest.trim(), Some(false))
    } else if let Some(rest) = clean.strip_suffix("pm") {
        (rest.trim(), Some(true))
    } else {
        (clean.as_str(), None)
    };

    let (h_str, m_str) = match time_part.split_once(':') {
        Some((h, m)) => (h, m),
        None => {
            // Bare hour like `3pm` requires am/pm so we don't match plain numbers
            ampm?;
            (time_part, "0")
        }
    };

    let mut hour: u32 = h_str.parse().ok()?;
    let min: u32 = m_str.parse().ok()?;
    if min > 59 {
        return None;
    }
    match ampm {
        Some(false) => {
            if hour == 0 || hour > 12 {
                return None;
            }
            if hour == 12 {
                hour = 0;
            }
        }
        Some(true) => {
            if hour == 0 || hour > 12 {
                return None;
            }
            if hour < 12 {
                hour += 12;
            }
        }
        None => {
            if hour > 23 {
                return None;
            }
        }
    }
    NaiveTime::from_hms_opt(hour, min, 0)
}

fn try_timezone_or_epoch(query: &str) -> Option<LauncherItem> {
    let trimmed = query.trim();
    let lower = trimmed.to_ascii_lowercase();

    // 1. Current Unix epoch (`now epoch`, `unix time`, `epoch`)
    if matches!(lower.as_str(), "epoch" | "now epoch" | "unix" | "unix time" | "timestamp") {
        let now = Utc::now();
        let secs = now.timestamp().to_string();
        return Some(LauncherItem {
            id: "convert:epoch:now".to_string(),
            category: LauncherCategory::Convert,
            title: secs.clone(),
            subtitle: Some(format!(
                "Current Unix Epoch (s) · {} · ↵ Copy",
                now.with_timezone(&Local).format("%Y-%m-%d %H:%M:%S %Z")
            )),
            icon: None,
            score: 965,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Copy,
                payload: secs,
            },
        });
    }

    // 2. Decode Unix epoch (`epoch 1734740000` or `unix 1734740000000`)
    if let Some(rest) = lower
        .strip_prefix("epoch ")
        .or_else(|| lower.strip_prefix("unix "))
    {
        let raw_num: i64 = rest.trim().parse().ok()?;
        let dt_utc: DateTime<Utc> = if raw_num.abs() > 10_000_000_000 {
            DateTime::from_timestamp_millis(raw_num)?
        } else {
            DateTime::from_timestamp(raw_num, 0)?
        };
        let local_str = dt_utc
            .with_timezone(&Local)
            .format("%Y-%m-%d %I:%M:%S %p %Z")
            .to_string();
        let iso = dt_utc.to_rfc3339();
        return Some(LauncherItem {
            id: format!("convert:epoch:{raw_num}"),
            category: LauncherCategory::Convert,
            title: local_str.clone(),
            subtitle: Some(format!("UTC: {iso} · ↵ Copy ISO")),
            icon: None,
            score: 970,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Copy,
                payload: iso,
            },
        });
    }

    // 3. `time in <city/tz>`
    if let Some(place) = lower
        .strip_prefix("time in ")
        .or_else(|| lower.strip_prefix("time "))
    {
        let (tz, label) = resolve_tz(place)?;
        let (formatted, date_label) = tz.format_now();
        let display_label = if label.is_empty() { tz.id_name() } else { label };
        return Some(LauncherItem {
            id: format!("convert:time:{}", tz.id_name()),
            category: LauncherCategory::Convert,
            title: format!("{formatted} — {display_label}"),
            subtitle: Some(format!("{date_label} · ↵ Copy")),
            icon: None,
            score: 965,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Copy,
                payload: formatted,
            },
        });
    }

    // 4. `<time> <from_tz> to/in <to_tz>` (e.g. `3pm EST to UTC`, `14:30 PST in Tokyo`)
    let sep = if lower.contains(" to ") {
        " to "
    } else if lower.contains(" in ") {
        " in "
    } else if lower.contains(" -> ") {
        " -> "
    } else {
        return None;
    };

    let (lhs, rhs) = lower.split_once(sep)?;
    let (to_tz, to_label) = resolve_tz(rhs)?;

    let lhs_tokens: Vec<&str> = lhs.split_whitespace().collect();
    if lhs_tokens.len() < 2 {
        return None;
    }

    // Handle `3:30 pm EST` as well as `3:30pm EST`
    let (time, from_tz_str) = if lhs_tokens.len() >= 3
        && matches!(lhs_tokens[1], "am" | "pm")
    {
        let combined = format!("{}{}", lhs_tokens[0], lhs_tokens[1]);
        (parse_clock_time(&combined)?, lhs_tokens[2..].join(" "))
    } else {
        (parse_clock_time(lhs_tokens[0])?, lhs_tokens[1..].join(" "))
    };

    let (from_tz, from_label) = resolve_tz(&from_tz_str)?;
    let today = from_tz.date_today();
    let naive_dt = today.and_time(time);
    let src_utc = from_tz.to_utc(naive_dt)?;
    let (src_formatted, src_date) = from_tz.format_from_utc(src_utc);
    let (dst_formatted, dst_date) = to_tz.format_from_utc(src_utc);
    let dst_name = if to_label.is_empty() { to_tz.id_name() } else { to_label };
    let src_name = if from_label.is_empty() { from_tz.id_name() } else { from_label };

    let day_diff = (dst_date - src_date).num_days();
    let day_note = match day_diff {
        1 => " (+1 day)",
        -1 => " (-1 day)",
        _ => "",
    };

    Some(LauncherItem {
        id: format!("convert:tz:{}:{}:{}", src_utc.timestamp(), from_tz.id_name(), to_tz.id_name()),
        category: LauncherCategory::Convert,
        title: format!("{dst_formatted}{day_note}"),
        subtitle: Some(format!("{src_formatted} ({src_name}) → {dst_name} · ↵ Copy")),
        icon: None,
        score: 970,
        requires_confirm: None,
        action: LauncherAction {
            action_type: LauncherActionType::Copy,
            payload: dst_formatted,
        },
    })
}

/// Evaluates inline unit, timezone, or Unix epoch conversion queries synchronously.
pub fn try_convert(query: &str) -> Option<LauncherItem> {
    try_unit_conversion(query).or_else(|| try_timezone_or_epoch(query))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_temperature_length_weight_and_data() {
        let f_to_c = try_convert("72 F to C").expect("temp");
        assert_eq!(f_to_c.action.payload, "22.2222");
        assert!(f_to_c.title.contains("°C"));

        let km_to_mi = try_convert("10 km in miles").expect("length");
        assert!(km_to_mi.title.starts_with("6.2137"));

        let compact = try_convert("100lb -> kg").expect("weight");
        assert!(compact.title.starts_with("45.3592"));

        let data = try_convert("2 gib to mib").expect("data");
        assert_eq!(data.action.payload, "2048");
    }

    #[test]
    fn converts_timezones_and_epoch() {
        let tz = try_convert("3pm EST to UTC").expect("tz");
        assert!(tz.title.contains("UTC"));

        let city = try_convert("time in Tokyo").expect("city");
        assert!(city.title.contains("Tokyo"));

        let ep = try_convert("epoch 1734740000").expect("epoch");
        assert!(ep.action.payload.starts_with("2024-12-21T00:13:20"));
    }
}
