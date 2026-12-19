//! Terminal output the way MacLisp did it: PRINC/PRIN1, TERPRI, and the
//! automatic line break when the cursor passes LINEL (79 for Haunt).

use crate::value::Value;
use std::io::Write;

/// LINEL is 79 in Haunt, but the original never breaks long lines
/// (MacLisp auto-TERPRI is off on its TTY), so linel 0 = unlimited.
pub struct Out {
    pub charpos: usize,
    pub linel: usize,
    buf: Vec<u8>,
    /// Captured output (for tests); when None, output goes to stdout.
    pub capture: Option<Vec<u8>>,
    /// Where output goes instead of stdout (the Haunt-map window).
    pub sink: Option<Box<dyn FnMut(&[u8])>>,
    /// Everything printed since the automatic map last looked.
    pub recent: Vec<u8>,
}

impl Out {
    pub fn new() -> Out {
        Out { charpos: 0, linel: 0, buf: Vec::new(), capture: None, sink: None, recent: Vec::new() }
    }

    pub fn flush(&mut self) {
        if let Some(c) = &mut self.capture {
            c.extend_from_slice(&self.buf);
        } else if let Some(s) = self.sink.as_mut() {
            s(&self.buf);
        } else {
            let so = std::io::stdout();
            let mut so = so.lock();
            let _ = so.write_all(&self.buf);
            let _ = so.flush();
        }
        self.buf.clear();
    }

    fn raw(&mut self, b: u8) {
        self.buf.push(b);
        self.recent.push(b);
    }

    pub fn terpri(&mut self) {
        self.raw(b'\n');
        self.charpos = 0;
    }

    /// TYO of one character, with MacLisp's charpos bookkeeping.
    pub fn tyo(&mut self, ch: u8) {
        match ch {
            b'\r' => {
                self.charpos = 0;
            }
            b'\n' => {
                self.raw(b'\n');
                self.charpos = 0;
            }
            8 => {
                if self.charpos > 0 {
                    self.charpos -= 1;
                }
                self.raw(8);
            }
            b'\t' => {
                self.charpos |= 7;
                self.advance(ch);
            }
            7 => self.raw(7),
            c if c < 32 && c != 27 => {
                // other control characters do not reach the terminal
                // (the ^Y in the ALICE COOPER message prints as nothing)
                self.charpos += 2;
            }
            _ => self.advance(ch),
        }
    }

    fn advance(&mut self, ch: u8) {
        self.charpos += 1;
        if self.linel > 0 && self.charpos > self.linel {
            self.raw(b'\n');
            self.charpos = 1;
        }
        self.raw(ch);
    }

    /// Format information sent before an atom is printed: if it will not
    /// fit on the rest of the line, start a new line first.
    fn fit(&mut self, len: usize) {
        if self.linel > 0 && self.charpos > 0 && self.charpos + len > self.linel {
            self.raw(b'\n');
            self.charpos = 0;
        }
    }

    pub fn princ_str(&mut self, s: &str) {
        self.fit(s.len());
        for b in s.bytes() {
            self.tyo(b);
        }
    }

    pub fn princ(&mut self, v: &Value) {
        match v {
            Value::List(l) if !l.is_empty() => {
                self.tyo(b'(');
                for (i, x) in l.iter().enumerate() {
                    if i > 0 {
                        self.tyo(b' ');
                    }
                    self.princ(x);
                }
                self.tyo(b')');
            }
            _ => {
                let s = princ_string(v);
                self.princ_str(&s);
            }
        }
    }
}

pub fn fmt_flonum(x: f64) -> String {
    // MacLisp prints flonums with a decimal point, e.g. 3.5, 10.0
    if x == x.trunc() && x.abs() < 1e16 {
        format!("{:.1}", x)
    } else {
        let s = format!("{}", x);
        s
    }
}

pub fn princ_string(v: &Value) -> String {
    match v {
        Value::Sym(s) => s.name().to_string(),
        Value::Int(i) => i.to_string(),
        Value::Flo(x) => fmt_flonum(*x),
        Value::List(l) => {
            if l.is_empty() {
                "NIL".to_string()
            } else {
                let parts: Vec<String> = l.iter().map(princ_string).collect();
                format!("({})", parts.join(" "))
            }
        }
    }
}

/// PRIN1: symbols are slashified so that they would read back.
pub fn prin1_string(v: &Value) -> String {
    match v {
        Value::Sym(s) => {
            let name = s.name();
            let mut out = String::new();
            if crate::reader::parse_number(&name).is_some() || &*name == "NIL" {
                out.push('/');
            }
            for ch in name.chars() {
                if ch.is_ascii_lowercase() || " ()';/|\"\t\r\n".contains(ch) || (ch == '.' && name.len() == 1) {
                    out.push('/');
                }
                out.push(ch);
            }
            out
        }
        Value::List(l) if !l.is_empty() => {
            let parts: Vec<String> = l.iter().map(prin1_string).collect();
            format!("({})", parts.join(" "))
        }
        _ => princ_string(v),
    }
}
