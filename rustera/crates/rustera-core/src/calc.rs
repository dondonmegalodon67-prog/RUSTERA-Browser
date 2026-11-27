//! Small calculator for the address bar. Parses numbers and operators only.

/// Returns the formatted result when the whole input is an arithmetic expression.
pub fn evaluate(input: &str) -> Option<String> {
    let text: Vec<char> = input.chars().filter(|c| !c.is_whitespace()).collect();
    // A lone number is not worth a suggestion.
    if text.len() > 100 || !text.iter().skip(1).any(|c| "+-*/%^".contains(*c)) {
        return None;
    }
    let mut p = Parser { text, at: 0 };
    let value = p.sum(0)?;
    if p.at != p.text.len() || !value.is_finite() {
        return None;
    }
    let mut out = format!("{value:.10}");
    if out.contains('.') {
        out = out.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    Some(if out == "-0" { "0".into() } else { out })
}

struct Parser {
    text: Vec<char>,
    at: usize,
}

impl Parser {
    fn take(&mut self, wanted: &str) -> Option<char> {
        let c = *self.text.get(self.at)?;
        wanted.contains(c).then(|| {
            self.at += 1;
            c
        })
    }

    fn sum(&mut self, depth: u32) -> Option<f64> {
        let mut v = self.product(depth)?;
        while let Some(op) = self.take("+-") {
            let r = self.product(depth)?;
            v = if op == '+' { v + r } else { v - r };
        }
        Some(v)
    }

    fn product(&mut self, depth: u32) -> Option<f64> {
        let mut v = self.signed(depth)?;
        while let Some(op) = self.take("*/%") {
            let r = self.signed(depth)?;
            v = match op {
                '*' => v * r,
                '/' => v / r,
                _ => v % r,
            };
        }
        Some(v)
    }

    fn signed(&mut self, depth: u32) -> Option<f64> {
        if depth > 30 {
            return None;
        }
        if self.take("-").is_some() {
            return Some(-self.signed(depth + 1)?);
        }
        let base = self.atom(depth)?;
        if self.take("^").is_some() {
            return Some(base.powf(self.signed(depth + 1)?));
        }
        Some(base)
    }

    fn atom(&mut self, depth: u32) -> Option<f64> {
        if self.take("(").is_some() {
            let v = self.sum(depth + 1)?;
            self.take(")")?;
            return Some(v);
        }
        let mut number = String::new();
        while let Some(c) = self.take("0123456789.,") {
            number.push(if c == ',' { '.' } else { c });
        }
        number.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::evaluate;

    #[test]
    fn arithmetic() {
        for (input, out) in [
            ("2+2*3", "8"),
            ("(2+2)*3", "12"),
            ("1/4", "0.25"),
            ("0,1+0,2", "0.3"),
            ("-2^2", "-4"),
            ("2^3^2", "512"),
            ("10 % 3", "1"),
        ] {
            assert_eq!(evaluate(input).as_deref(), Some(out), "{input}");
        }
    }

    #[test]
    fn ignores_other_text() {
        let deep = format!("{}1+1{}", "(".repeat(40), ")".repeat(40));
        for input in [
            "42",
            "-5",
            "rust",
            "1+",
            "(1+2",
            "1/0",
            "192.168.1.1",
            "a+b",
            deep.as_str(),
        ] {
            assert!(evaluate(input).is_none(), "{input}");
        }
    }
}
