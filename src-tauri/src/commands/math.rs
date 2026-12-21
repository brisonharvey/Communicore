use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};

const MATH_FUNCTIONS: &[&str] = &[
    "sqrt(", "abs(", "sin(", "cos(", "tan(", "asin(", "acos(", "atan(", "ln(", "log(", "log10(",
    "exp(", "floor(", "ceil(", "round(",
];

/// Evaluates an explicit (`= ...`) or implicit arithmetic expression instantly.
pub fn evaluate_math(raw_query: &str) -> Option<LauncherItem> {
    let trimmed = raw_query.trim();
    if trimmed.is_empty() {
        return None;
    }

    let (explicit, expr_raw) = if let Some(rest) = trimmed.strip_prefix('=') {
        (true, rest.trim())
    } else {
        (false, trimmed)
    };

    if expr_raw.is_empty() {
        return None;
    }

    if !explicit && !looks_like_math(expr_raw) {
        return None;
    }

    let normalized = preprocess_expression(expr_raw);
    let value = meval::eval_str(&normalized).ok()?;

    if !value.is_finite() {
        return None;
    }

    let formatted = format_number(value);
    Some(LauncherItem {
        id: format!("math:{expr_raw}"),
        category: LauncherCategory::Math,
        title: formatted.clone(),
        subtitle: Some(format!("{expr_raw}  ·  Enter to copy")),
        icon: None,
        score: 1000,
        requires_confirm: None,
        action: LauncherAction {
            action_type: LauncherActionType::Copy,
            payload: formatted,
        },
    })
}

fn looks_like_math(expr: &str) -> bool {
    let lower = expr.to_ascii_lowercase();
    let has_digit = lower.chars().any(|c| c.is_ascii_digit());
    let has_func = MATH_FUNCTIONS.iter().any(|f| lower.contains(f));
    let has_operator = lower
        .chars()
        .any(|c| matches!(c, '+' | '-' | '*' | '/' | '^' | '%'));

    if has_func {
        return true;
    }

    if !has_digit {
        return false;
    }

    // Require an arithmetic operator or "of" percentage expression when implicit,
    // so bare numbers like "2026" don't hijack normal app/file search.
    if has_operator {
        // Reject paths like "/home/user/2026" or "file-2026.txt"
        let has_only_math_chars = lower.chars().all(|c| {
            c.is_ascii_digit()
                || c.is_ascii_whitespace()
                || matches!(c, '+' | '-' | '*' | '/' | '^' | '%' | '(' | ')' | '.' | ',')
        }) || lower.contains(" of ");
        return has_only_math_chars;
    }

    false
}

fn preprocess_expression(expr: &str) -> String {
    // Support "<num>% of <num>" case-insensitively
    let lower = expr.to_ascii_lowercase();
    if let Some(idx) = lower.find("% of ") {
        let lhs = strip_thousands_commas(expr[..idx].trim());
        let rhs = strip_thousands_commas(expr[idx + 5..].trim());
        if !lhs.is_empty() && !rhs.is_empty() {
            return format!("(({lhs}) / 100) * ({rhs})");
        }
    }

    strip_thousands_commas(expr)
}

fn strip_thousands_commas(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());

    for (i, &ch) in chars.iter().enumerate() {
        if ch == ',' {
            let prev_digit = i > 0 && chars[i - 1].is_ascii_digit();
            let next_digit = i + 1 < chars.len() && chars[i + 1].is_ascii_digit();
            if prev_digit && next_digit {
                continue;
            }
        }
        out.push(ch);
    }

    out
}

fn format_number(value: f64) -> String {
    let cleaned = if value.abs() < 1e-12 { 0.0 } else { value };

    // Use scientific notation for very large or very small non-zero values
    let abs = cleaned.abs();
    if abs != 0.0 && (abs >= 1e12 || abs < 1e-6) {
        return format!("{cleaned:.6e}");
    }

    // Round to 10 decimal places to suppress classic IEEE-754 noise like 0.30000000000000004
    let rounded = (cleaned * 1e10).round() / 1e10;
    if rounded.fract() == 0.0 {
        format!("{:.0}", rounded)
    } else {
        let s = format!("{rounded:.10}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_explicit_math() {
        let item = evaluate_math("= 2 + 2 * 3").expect("should evaluate");
        assert_eq!(item.title, "8");
        assert_eq!(item.action.action_type, LauncherActionType::Copy);
        assert_eq!(item.action.payload, "8");
    }

    #[test]
    fn evaluates_implicit_arithmetic_and_fp_cleanup() {
        let item = evaluate_math("0.1 + 0.2").expect("should evaluate");
        assert_eq!(item.title, "0.3");
    }

    #[test]
    fn evaluates_percentage_of() {
        let item = evaluate_math("15% of 200").expect("should evaluate");
        assert_eq!(item.title, "30");
    }

    #[test]
    fn ignores_bare_text_and_paths() {
        assert!(evaluate_math("firefox").is_none());
        assert!(evaluate_math("2026").is_none());
        assert!(evaluate_math("/home/user/report").is_none());
        assert!(evaluate_math("my-file-2").is_none());
    }

    #[test]
    fn evaluates_functions_and_commas() {
        assert_eq!(evaluate_math("sqrt(144)").unwrap().title, "12");
        assert_eq!(evaluate_math("= 1,000 + 250").unwrap().title, "1250");
    }
}
