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
    let value = eval_expr(&normalized).ok()?;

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

/// Zero-dependency recursive-descent evaluator for standard arithmetic, powers,
/// parentheses, `pi`/`e` constants, and common math functions.
fn eval_expr(input: &str) -> Result<f64, String> {
    let mut parser = MathParser::new(input);
    let value = parser.parse_additive()?;
    parser.skip_ws();
    if parser.pos < parser.bytes.len() {
        return Err(format!("Unexpected token at byte {}", parser.pos));
    }
    Ok(value)
}

const MAX_MATH_DEPTH: usize = 128;

struct MathParser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl<'a> MathParser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
            depth: 0,
        }
    }

    fn enter(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.depth > MAX_MATH_DEPTH {
            return Err("Expression nesting too deep".to_string());
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn parse_additive(&mut self) -> Result<f64, String> {
        let mut lhs = self.parse_multiplicative()?;
        while let Some(op) = self.peek() {
            match op {
                b'+' => {
                    self.pos += 1;
                    lhs += self.parse_multiplicative()?;
                }
                b'-' => {
                    self.pos += 1;
                    lhs -= self.parse_multiplicative()?;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_multiplicative(&mut self) -> Result<f64, String> {
        let mut lhs = self.parse_unary()?;
        while let Some(op) = self.peek() {
            match op {
                b'*' => {
                    self.pos += 1;
                    lhs *= self.parse_unary()?;
                }
                b'/' => {
                    self.pos += 1;
                    let rhs = self.parse_unary()?;
                    if rhs == 0.0 {
                        return Err("Division by zero".to_string());
                    }
                    lhs /= rhs;
                }
                b'%' => {
                    self.pos += 1;
                    let rhs = self.parse_unary()?;
                    if rhs == 0.0 {
                        return Err("Modulo by zero".to_string());
                    }
                    lhs %= rhs;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(b'+') => {
                self.pos += 1;
                self.enter()?;
                let v = self.parse_unary();
                self.leave();
                v
            }
            Some(b'-') => {
                self.pos += 1;
                self.enter()?;
                let v = self.parse_unary().map(|x| -x);
                self.leave();
                v
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<f64, String> {
        let base = self.parse_primary()?;
        if self.peek() == Some(b'^') {
            self.pos += 1;
            self.enter()?;
            let exp = self.parse_unary();
            self.leave();
            return Ok(base.powf(exp?));
        }
        Ok(base)
    }

    fn parse_primary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(b'(') => {
                self.pos += 1;
                self.enter()?;
                let val = self.parse_additive();
                self.leave();
                let val = val?;
                if self.peek() != Some(b')') {
                    return Err("Missing closing parenthesis".to_string());
                }
                self.pos += 1;
                Ok(val)
            }
            Some(b) if b.is_ascii_digit() || b == b'.' => self.parse_number(),
            Some(b) if b.is_ascii_alphabetic() => self.parse_ident_or_call(),
            _ => Err("Expected expression".to_string()),
        }
    }

    fn parse_number(&mut self) -> Result<f64, String> {
        self.skip_ws();
        let start = self.pos;
        let mut seen_dot = false;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_digit() {
                self.pos += 1;
            } else if b == b'.' && !seen_dot {
                seen_dot = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'e' | b'E') {
            let save = self.pos;
            self.pos += 1;
            if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'+' | b'-') {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
            if self.pos == exp_start {
                self.pos = save;
            }
        }
        self.src[start..self.pos]
            .parse::<f64>()
            .map_err(|_| "Invalid number".to_string())
    }

    fn parse_ident_or_call(&mut self) -> Result<f64, String> {
        self.skip_ws();
        let start = self.pos;
        while self.pos < self.bytes.len()
            && (self.bytes[self.pos].is_ascii_alphanumeric() || self.bytes[self.pos] == b'_')
        {
            self.pos += 1;
        }
        let ident = self.src[start..self.pos].to_ascii_lowercase();
        if self.peek() == Some(b'(') {
            self.pos += 1;
            let arg = self.parse_additive()?;
            if self.peek() != Some(b')') {
                return Err(format!("Missing closing ')' for {ident}"));
            }
            self.pos += 1;
            let out = match ident.as_str() {
                "sqrt" => arg.sqrt(),
                "abs" => arg.abs(),
                "sin" => arg.sin(),
                "cos" => arg.cos(),
                "tan" => arg.tan(),
                "asin" => arg.asin(),
                "acos" => arg.acos(),
                "atan" => arg.atan(),
                "ln" => arg.ln(),
                "log" | "log10" => arg.log10(),
                "log2" => arg.log2(),
                "exp" => arg.exp(),
                "floor" => arg.floor(),
                "ceil" => arg.ceil(),
                "round" => arg.round(),
                _ => return Err(format!("Unknown function: {ident}")),
            };
            Ok(out)
        } else {
            match ident.as_str() {
                "pi" => Ok(std::f64::consts::PI),
                "e" => Ok(std::f64::consts::E),
                _ => Err(format!("Unknown identifier: {ident}")),
            }
        }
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

    #[test]
    fn respects_exponent_precedence_and_depth_limit() {
        assert_eq!(evaluate_math("= -2^2").unwrap().title, "-4");
        assert_eq!(evaluate_math("= (-2)^2").unwrap().title, "4");
        assert_eq!(evaluate_math("= 2^-3").unwrap().title, "0.125");
        let deep = format!("={}1{}", "(".repeat(200), ")".repeat(200));
        assert!(evaluate_math(&deep).is_none());
    }
}
