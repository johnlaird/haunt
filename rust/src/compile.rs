//! Production compiler.  Turns an OPS4 production (a list containing
//! `-->`) into patterns, following the parse in Forgy's OPS4.MCL
//! (CMP-PRIN-FORM, CMP-CONDITION, CMP-CE*, CMP-LIST) so that odd source
//! is read exactly as OPS4 read it.  It also computes the conflict
//! resolution rating: 5000000*conditions + 5000*constants + creation time.

use crate::value::{Sym, Value};

/// Variable types; OPS4 + USER.LSP define =, #, < and >.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VarKind {
    Eq,
    Ne,
    Le, // <X : a number <= the =X binding
    Ge, // >X : a number >= the =X binding
}

#[derive(Clone, Debug)]
pub enum Pat {
    Const(Value),
    DontCare,
    Var(VarKind, Sym), // Sym is the root name (without the type character)
    Pred(Sym, Vec<Value>),
    And(Vec<Pat>),
    List { items: Vec<Pat>, seg: Option<Box<Pat>> },
}

#[derive(Clone, Debug)]
pub enum Cond {
    Pos(Pat),
    Neg(Vec<Cond>),
}

#[derive(Debug)]
pub struct Production {
    pub serial: usize,
    pub name: Option<Sym>,
    pub lhs: Vec<Cond>,
    pub rhs: Vec<Value>,
    pub rating: i64,
    /// number of positive condition elements at top level (token length)
    pub npos: usize,
    /// first atoms that can start a matching element, for indexing
    pub keys: Vec<Option<Value>>,
    pub source: Value,
}

pub struct Ctx {
    pub lhs_fns: Vec<Sym>,
    pub var_chars: Vec<char>,
}

impl Ctx {
    pub fn new() -> Ctx {
        let lhs_fns = ["<<", ">>", "<=", ">=", "<ANY>", "<NOTANY>", "<TYPE>", "<LT>", "<GT>"]
            .iter()
            .map(|s| Sym::intern(s))
            .collect();
        Ctx { lhs_fns, var_chars: vec!['=', '#', '<', '>'] }
    }
    fn variablep(&self, v: &Value) -> Option<char> {
        let s = v.as_sym()?;
        let c = s.name().chars().next()?;
        if self.var_chars.contains(&c) { Some(c) } else { None }
    }
    fn userdefp(&self, v: &Value) -> bool {
        match v.as_list() {
            Some(l) if !l.is_empty() => match l[0].as_sym() {
                Some(s) => self.lhs_fns.contains(&s),
                None => false,
            },
            _ => false,
        }
    }
}

struct St<'a> {
    ctx: &'a Ctx,
    special: i64,
    constants: i64,
}

fn is_sym(v: &Value, name: &str) -> bool {
    v.is_sym_named(name)
}

pub fn compile(ctx: &Ctx, serial: usize, name: Option<Sym>, matrix: &Value) -> Result<Production, String> {
    let items = matrix.as_list().ok_or("production is not a list")?;
    let arrow = items
        .iter()
        .position(|x| is_sym(x, "-->"))
        .ok_or("no --> in production")?;
    let mut st = St { ctx, special: 0, constants: 0 };
    let lhs = st.prin_form(&items[..arrow])?;
    let npos = lhs.iter().filter(|c| matches!(c, Cond::Pos(_))).count();
    let keys = lhs
        .iter()
        .filter_map(|c| match c {
            Cond::Pos(p) => Some(key_of(p)),
            _ => None,
        })
        .collect();
    let rating = 5_000_000 * st.special + 5000 * st.constants + serial as i64;
    Ok(Production {
        serial,
        name,
        lhs,
        rhs: items[arrow + 1..].to_vec(),
        rating,
        npos,
        keys,
        source: matrix.clone(),
    })
}

/// The FIRST-ATOM an element must have to match this pattern, if fixed.
pub fn key_of(p: &Pat) -> Option<Value> {
    match p {
        Pat::Const(v) => Some(v.first_atom()),
        Pat::And(ps) => ps.iter().find_map(key_of),
        Pat::List { items, .. } => items.first().and_then(key_of),
        _ => None,
    }
}

impl<'a> St<'a> {
    /// CMP-PRIN-FORM: a sequence of condition elements, `- ce`, `(<NOT> ...)`.
    fn prin_form(&mut self, form: &[Value]) -> Result<Vec<Cond>, String> {
        if form.is_empty() {
            return Err("Null LHS or null argument to <NOT>".into());
        }
        let mut out = Vec::new();
        let mut x = form;
        let mut seen_pos = false;
        while !x.is_empty() {
            if is_sym(&x[0], "-") {
                if !seen_pos {
                    return Err("First condition element cannot be negated".into());
                }
                let inner = x.get(1).cloned().unwrap_or_else(Value::nil);
                out.push(Cond::Neg(self.prin_form(&[inner])?));
                x = if x.len() >= 2 { &x[2..] } else { &x[1..] };
            } else if is_not(&x[0]) {
                if !seen_pos {
                    return Err("First condition element cannot be negated".into());
                }
                let l = x[0].as_list().unwrap();
                out.push(Cond::Neg(self.prin_form(&l[1..])?));
                x = &x[1..];
            } else {
                seen_pos = true;
                let (p, rest) = self.condition(x)?;
                out.push(Cond::Pos(p));
                x = rest;
            }
        }
        Ok(out)
    }

    /// CMP-CONDITION / CMP-CE*: one element description, possibly joined by `&`.
    fn condition<'b>(&mut self, x: &'b [Value]) -> Result<(Pat, &'b [Value]), String> {
        self.special += 1;
        self.ce_star(x, false)
    }

    /// CMP-CE* (cea=false) or CMP-CEA* (cea=true).
    fn ce_star<'b>(&mut self, x: &'b [Value], cea: bool) -> Result<(Pat, &'b [Value]), String> {
        let mut parts = Vec::new();
        let mut x = x;
        loop {
            if x.is_empty() {
                return Err("Illegal CE*".into());
            }
            parts.push(if cea { self.cea(&x[0])? } else { self.ce(&x[0])? });
            if x.len() >= 2 && is_sym(&x[1], "&") {
                x = &x[2..];
            } else {
                x = &x[1..];
                break;
            }
        }
        let p = if parts.len() == 1 { parts.pop().unwrap() } else { Pat::And(parts) };
        Ok((p, x))
    }

    fn ce(&mut self, x: &Value) -> Result<Pat, String> {
        match x.as_list() {
            Some(l) if !l.is_empty() && !self.ctx.userdefp(x) => self.list(l),
            _ => self.cea(x),
        }
    }

    fn cea(&mut self, x: &Value) -> Result<Pat, String> {
        if let Some(c) = self.ctx.variablep(x) {
            let name = x.as_sym().unwrap().name();
            if &*name == "=" {
                return Ok(Pat::DontCare);
            }
            let root = Sym::intern(&name[c.len_utf8()..]);
            let kind = match c {
                '=' => VarKind::Eq,
                '#' => VarKind::Ne,
                '<' => VarKind::Le,
                _ => VarKind::Ge,
            };
            return Ok(Pat::Var(kind, root));
        }
        let constantp = x.is_number() || x.as_sym().is_some() || x.is_nil();
        if constantp {
            self.constants += 1;
            return Ok(Pat::Const(x.clone()));
        }
        if self.ctx.userdefp(x) {
            let l = x.as_list().unwrap();
            return Ok(Pat::Pred(l[0].as_sym().unwrap(), l[1..].to_vec()));
        }
        Err(format!("Unidentifiable condition element {:?}", x))
    }

    /// CMP-LIST
    fn list(&mut self, l: &[Value]) -> Result<Pat, String> {
        let mut items = Vec::new();
        let mut a = l;
        let mut seg = None;
        while !a.is_empty() {
            let (p, rest) = self.ce_star(a, false)?;
            items.push(p);
            a = rest;
            if !a.is_empty() && is_sym(&a[0], "!") {
                let (p, rest) = self.ce_star(&a[1..], true)?;
                if !rest.is_empty() {
                    return Err("Extra form in SEGMENT".into());
                }
                seg = Some(Box::new(p));
                break;
            }
        }
        Ok(Pat::List { items, seg })
    }
}

fn is_not(v: &Value) -> bool {
    match v.as_list() {
        Some(l) if !l.is_empty() => is_sym(&l[0], "<NOT>"),
        _ => false,
    }
}
