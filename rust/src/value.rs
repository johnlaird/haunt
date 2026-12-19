//! Lisp data: the only types OPS4 productions use (MacLisp symbols,
//! fixnums, flonums and lists).  NIL is the empty list.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Sym(pub u32);

thread_local! {
    static NAMES: RefCell<(Vec<Rc<str>>, HashMap<Rc<str>, u32>)> = RefCell::new((Vec::new(), HashMap::new()));
}

impl Sym {
    pub fn intern(name: &str) -> Sym {
        NAMES.with(|n| {
            let mut n = n.borrow_mut();
            if let Some(&i) = n.1.get(name) {
                return Sym(i);
            }
            let rc: Rc<str> = Rc::from(name);
            let i = n.0.len() as u32;
            n.0.push(rc.clone());
            n.1.insert(rc, i);
            Sym(i)
        })
    }
    pub fn name(self) -> Rc<str> {
        NAMES.with(|n| n.borrow().0[self.0 as usize].clone())
    }
}

impl fmt::Debug for Sym {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

#[derive(Clone)]
pub enum Value {
    Sym(Sym),
    Int(i64),
    Flo(f64),
    List(Rc<Vec<Value>>),
}

impl PartialEq for Value {
    fn eq(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Sym(a), Value::Sym(b)) => a == b,
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Flo(a), Value::Flo(b)) => a == b,
            (Value::List(a), Value::List(b)) => Rc::ptr_eq(a, b) || a[..] == b[..],
            _ => false,
        }
    }
}
impl Eq for Value {}

impl std::hash::Hash for Value {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        match self {
            Value::Sym(s) => { 0u8.hash(h); s.hash(h) }
            Value::Int(i) => { 1u8.hash(h); i.hash(h) }
            Value::Flo(x) => { 2u8.hash(h); x.to_bits().hash(h) }
            Value::List(l) => { 3u8.hash(h); l.len().hash(h); for v in l.iter() { v.hash(h) } }
        }
    }
}

impl Value {
    pub fn sym(name: &str) -> Value {
        Value::Sym(Sym::intern(name))
    }
    pub fn nil() -> Value {
        Value::List(Rc::new(Vec::new()))
    }
    pub fn list(v: Vec<Value>) -> Value {
        Value::List(Rc::new(v))
    }
    pub fn is_nil(&self) -> bool {
        matches!(self, Value::List(l) if l.is_empty())
    }
    /// MacLisp ATOM: everything except a non-empty list.
    pub fn is_atom(&self) -> bool {
        match self {
            Value::List(l) => l.is_empty(),
            _ => true,
        }
    }
    pub fn as_sym(&self) -> Option<Sym> {
        match self {
            Value::Sym(s) => Some(*s),
            _ => None,
        }
    }
    pub fn as_list(&self) -> Option<&[Value]> {
        match self {
            Value::List(l) => Some(&l[..]),
            _ => None,
        }
    }
    pub fn is_number(&self) -> bool {
        matches!(self, Value::Int(_) | Value::Flo(_))
    }
    pub fn is_sym_named(&self, name: &str) -> bool {
        match self {
            Value::Sym(s) => &*s.name() == name,
            _ => false,
        }
    }
    /// FIRST-ATOM: the key OPS4 uses to partition working memory.
    pub fn first_atom(&self) -> Value {
        match self {
            Value::Sym(_) => self.clone(),
            Value::Int(_) | Value::Flo(_) => Value::sym("<NUMBER>"),
            Value::List(l) => {
                if l.is_empty() { Value::nil() } else { l[0].first_atom() }
            }
        }
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", crate::printer::prin1_string(self))
    }
}
