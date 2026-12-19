//! A small MacLisp reader, enough for the Haunt source files:
//! `;` comments, `|...|` and `/` escapes, `'` quote, decimal numbers,
//! and upper-casing of unescaped letters.

use crate::value::Value;

pub fn read_all(text: &str) -> Vec<Value> {
    let chars: Vec<char> = text.chars().collect();
    let mut r = Reader { c: chars, i: 0 };
    let mut out = Vec::new();
    loop {
        r.skip_ws();
        if r.i >= r.c.len() {
            break;
        }
        match r.read() {
            Some(v) => out.push(v),
            None => {}
        }
    }
    out
}

struct Reader {
    c: Vec<char>,
    i: usize,
}

impl Reader {
    fn skip_ws(&mut self) {
        while self.i < self.c.len() {
            let ch = self.c[self.i];
            if ch == ';' {
                while self.i < self.c.len() && self.c[self.i] != '\n' {
                    self.i += 1;
                }
            } else if ch.is_whitespace() || (ch as u32) < 32 {
                self.i += 1;
            } else {
                break;
            }
        }
    }

    /// Returns None for a stray `)`.
    fn read(&mut self) -> Option<Value> {
        self.skip_ws();
        let ch = self.c[self.i];
        match ch {
            '(' => {
                self.i += 1;
                let mut items = Vec::new();
                loop {
                    self.skip_ws();
                    if self.i >= self.c.len() {
                        break;
                    }
                    if self.c[self.i] == ')' {
                        self.i += 1;
                        break;
                    }
                    if let Some(v) = self.read() {
                        items.push(v);
                    }
                }
                Some(Value::list(items))
            }
            ')' => {
                self.i += 1;
                None
            }
            '\'' => {
                self.i += 1;
                let v = self.read().unwrap_or_else(Value::nil);
                Some(Value::list(vec![Value::sym("QUOTE"), v]))
            }
            _ => Some(self.atom()),
        }
    }

    fn atom(&mut self) -> Value {
        let mut name = String::new();
        let mut escaped = false;
        while self.i < self.c.len() {
            let ch = self.c[self.i];
            if ch == '|' {
                escaped = true;
                self.i += 1;
                while self.i < self.c.len() && self.c[self.i] != '|' {
                    if self.c[self.i] == '/' && self.i + 1 < self.c.len() {
                        self.i += 1;
                    }
                    name.push(self.c[self.i]);
                    self.i += 1;
                }
                self.i += 1;
            } else if ch == '/' && self.i + 1 < self.c.len() {
                escaped = true;
                name.push(self.c[self.i + 1]);
                self.i += 2;
            } else if ch.is_whitespace() || (ch as u32) < 32 || ch == '(' || ch == ')' || ch == ';' || ch == '\'' {
                break;
            } else {
                name.push(ch.to_ascii_uppercase());
                self.i += 1;
            }
        }
        if !escaped {
            if let Some(n) = parse_number(&name) {
                return n;
            }
            if name == "NIL" {
                return Value::nil();
            }
        }
        Value::sym(&name)
    }
}

/// MacLisp number syntax with IBASE 10: `12`, `12.`, `-3`, `1.5`, `.5`, `1.0E3`.
pub fn parse_number(s: &str) -> Option<Value> {
    let b = s.as_bytes();
    if b.is_empty() {
        return None;
    }
    let mut i = 0;
    if b[0] == b'+' || b[0] == b'-' {
        i = 1;
    }
    let digits_start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let int_digits = i - digits_start;
    if i == b.len() {
        if int_digits == 0 {
            return None;
        }
        return s.parse::<i64>().ok().map(Value::Int);
    }
    if b[i] == b'.' && i + 1 == b.len() && int_digits > 0 {
        return s[..i].parse::<i64>().ok().map(Value::Int);
    }
    // flonum: digits . digits [E exp]  or digits E exp
    let mut j = i;
    let mut frac_digits = 0;
    if b[j] == b'.' {
        j += 1;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
            frac_digits += 1;
        }
    }
    if int_digits + frac_digits == 0 {
        return None;
    }
    let mut has_exp = false;
    if j < b.len() && (b[j] == b'E' || b[j] == b'e') {
        let mut k = j + 1;
        if k < b.len() && (b[k] == b'+' || b[k] == b'-') {
            k += 1;
        }
        let ks = k;
        while k < b.len() && b[k].is_ascii_digit() {
            k += 1;
        }
        if k == ks {
            return None;
        }
        j = k;
        has_exp = true;
    }
    if j != b.len() {
        return None;
    }
    if b[i] != b'.' && !has_exp {
        return None;
    }
    s.replace('E', "e").parse::<f64>().ok().map(Value::Flo)
}
