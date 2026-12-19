//! The OPS4 interpreter: working memory, match, conflict resolution and
//! act, following Forgy's OPS4.MCL (1979) as loaded into HAUNT.
//!
//! OPS4 used a Rete network.  This engine matches productions directly,
//! but keeps the conflict set exactly as the network did: an
//! instantiation enters the set when a working-memory change creates it
//! (or a <REASSERT> renews one of its elements), leaves it when it fires
//! or stops matching, and newer entries sit at the front of the list.

use crate::compile::{Cond, Pat, Production, VarKind};
use crate::printer::Out;
use crate::rng::Random;
use crate::value::{Sym, Value};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub type WmeId = u64;

#[derive(Clone)]
pub struct Wme {
    pub value: Value,
    pub time: i64,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct InstKey {
    pub prod: usize,
    pub data: Vec<WmeId>,
}

pub struct Engine {
    pub prods: Rc<Vec<Production>>,
    pub wm: HashMap<WmeId, Wme>,
    /// WMPART*: element ids by first atom, newest first
    pub parts: HashMap<Value, Vec<WmeId>>,
    pub by_value: HashMap<Value, WmeId>,
    next_id: WmeId,
    pub action_count: i64,
    pub cycle_count: i64,
    pub conflict_set: Vec<InstKey>,
    matches: Vec<HashSet<Vec<WmeId>>>,
    /// productions to re-match when an element with this first atom changes
    index: HashMap<Value, Vec<usize>>,
    any_index: Vec<usize>,
    add_list: Vec<Value>,
    delete_list: Vec<WmeId>,
    reassert_list: Vec<Value>,
    halt: bool,
    pub out: Out,
    pub rng: Random,
    pub globals: HashMap<Sym, Value>,
    var_memory: Vec<(Sym, Value)>,
    bindings: HashMap<Sym, Value>,
    rhs_vars: HashSet<Sym>,
    segment: bool,
    last_genbind: i64,
    read_line: Vec<u8>,
    pub input: Box<dyn FnMut() -> Option<String>>,
    /// Called with the current PLACE (e.g. "LAWN ISIDE 5 4") before each read.
    pub place_hook: Option<Box<dyn FnMut(String)>>,
    /// Called with the game clock ("22:04") and the score before each read.
    pub status_hook: Option<Box<dyn FnMut(String, i64)>>,
    /// The automatic map: it watches working memory before each read, and
    /// draws itself in the console if `console` is set (haunt --map).
    pub automap: Option<crate::automap::AutoMap>,
    /// Called with the explored part of the current area before each read (Haunt-map).
    pub map_hook: Option<Box<dyn FnMut(Option<crate::automap::MapView>)>>,
    pub trace: bool,
    pub tie_warnings: bool,
    pub exit_requested: bool,
    /// stop main after this many firings (for probes)
    cycle_limit: Option<i64>,
    // statistics kept by OPS4
    total_wm: i64,
    max_wm: i64,
    total_cs: i64,
    max_cs: i64,
}

#[derive(Debug)]
pub enum Stop {
    Halt,
    NoProduction,
    Exit,
}

impl Engine {
    pub fn new(prods: Vec<Production>) -> Engine {
        let n = prods.len();
        let mut index: HashMap<Value, Vec<usize>> = HashMap::new();
        let mut any_index = Vec::new();
        for (i, p) in prods.iter().enumerate() {
            let mut keys = Vec::new();
            let mut any = false;
            collect_keys(&p.lhs, &mut keys, &mut any);
            if any {
                any_index.push(i);
            } else {
                keys.sort_by_key(|k| format!("{:?}", k));
                keys.dedup();
                for k in keys {
                    index.entry(k).or_default().push(i);
                }
            }
        }
        Engine {
            prods: Rc::new(prods),
            wm: HashMap::new(),
            parts: HashMap::new(),
            by_value: HashMap::new(),
            next_id: 1,
            action_count: 0,
            cycle_count: 0,
            conflict_set: Vec::new(),
            matches: vec![HashSet::new(); n],
            index,
            any_index,
            add_list: Vec::new(),
            delete_list: Vec::new(),
            reassert_list: Vec::new(),
            halt: false,
            out: Out::new(),
            rng: Random::from_image(),
            globals: HashMap::new(),
            var_memory: Vec::new(),
            bindings: HashMap::new(),
            rhs_vars: HashSet::new(),
            segment: false,
            last_genbind: 0,
            read_line: Vec::new(),
            input: Box::new(|| None),
            place_hook: None,
            status_hook: None,
            automap: None,
            map_hook: None,
            trace: false,
            tie_warnings: false,
            exit_requested: false,
            cycle_limit: None,
            total_wm: 0,
            max_wm: 0,
            total_cs: 0,
            max_cs: 0,
        }
    }

    // ------------------------------------------------------------------
    // Working memory (FIND-EQUAL-WME, ASSERT, DENY, REASSERT)

    /// FIND-EQUAL-WME: every call counts as an action and, if the element
    /// is present, gives it a fresh time tag.
    fn find_equal_wme(&mut self, v: &Value, add: bool) -> (Option<WmeId>, bool) {
        self.action_count += 1;
        if let Some(&id) = self.by_value.get(v) {
            self.wm.get_mut(&id).unwrap().time = self.action_count;
            return (Some(id), false);
        }
        if !add {
            return (None, false);
        }
        let id = self.next_id;
        self.next_id += 1;
        self.wm.insert(id, Wme { value: v.clone(), time: self.action_count });
        self.by_value.insert(v.clone(), id);
        self.parts.entry(v.first_atom()).or_default().insert(0, id);
        (Some(id), true)
    }

    fn in_pending(&self, v: &Value) -> bool {
        self.add_list.iter().any(|x| x == v)
            || self.delete_list.iter().any(|id| &self.wm[id].value == v)
    }

    pub fn assert(&mut self, v: Value) {
        if v.is_nil() || self.in_pending(&v) {
            return;
        }
        self.add_list.insert(0, v);
    }

    pub fn reassert(&mut self, v: Value) {
        if v.is_nil() || self.in_pending(&v) {
            return;
        }
        self.add_list.insert(0, v.clone());
        self.reassert_list.insert(0, v);
    }

    pub fn deny(&mut self, v: Value) {
        if v.is_nil() || self.in_pending(&v) {
            return;
        }
        if let (Some(id), _) = self.find_equal_wme(&v, false) {
            self.delete_list.insert(0, id);
        }
    }

    // ------------------------------------------------------------------
    // Matching

    fn affected(&self, v: &Value) -> Vec<usize> {
        let mut ps: Vec<usize> = self.index.get(&v.first_atom()).cloned().unwrap_or_default();
        ps.extend(self.any_index.iter().copied());
        ps.sort_unstable();
        ps.dedup();
        ps
    }

    fn candidates(&self, p: &Pat) -> Vec<WmeId> {
        match crate::compile::key_of(p) {
            Some(k) => self.parts.get(&k).cloned().unwrap_or_default(),
            None => {
                let mut all: Vec<WmeId> = self.wm.keys().copied().collect();
                all.sort_unstable_by(|a, b| b.cmp(a));
                all
            }
        }
    }

    /// All instantiations of production `pi` in the current working memory.
    pub fn match_all(&self, pi: usize) -> Vec<Vec<WmeId>> {
        let p = &self.prods[pi];
        let mut out = Vec::new();
        let mut m = Matcher { eng: self, env: Vec::new(), pending: Vec::new() };
        let mut data = Vec::new();
        m.conds(&p.lhs, 0, &mut data, &mut |d| out.push(d.to_vec()));
        out
    }

    /// Bindings of the top-level variables for one instantiation.
    fn bind_inst(&self, pi: usize, data: &[WmeId]) -> HashMap<Sym, Value> {
        let p = &self.prods[pi];
        let mut m = Matcher { eng: self, env: Vec::new(), pending: Vec::new() };
        let mut result = HashMap::new();
        let mut found = false;
        m.conds_fixed(&p.lhs, 0, data, &mut |env| {
            if !found {
                found = true;
                for (k, v) in env {
                    result.entry(*k).or_insert_with(|| v.clone());
                }
            }
        });
        result
    }

    fn rematch(&mut self, pi: usize) {
        let now: HashSet<Vec<WmeId>> = self.match_all(pi).into_iter().collect();
        let before = std::mem::take(&mut self.matches[pi]);
        // removed instantiations leave the conflict set
        for d in before.iter() {
            if !now.contains(d) {
                let key = InstKey { prod: pi, data: d.clone() };
                if let Some(pos) = self.conflict_set.iter().position(|k| *k == key) {
                    self.conflict_set.remove(pos);
                }
            }
        }
        // new instantiations enter at the front
        let mut added: Vec<&Vec<WmeId>> = now.iter().filter(|d| !before.contains(*d)).collect();
        added.sort();
        for d in added {
            self.conflict_set.insert(0, InstKey { prod: pi, data: d.clone() });
        }
        self.matches[pi] = now;
    }

    fn real_deny(&mut self, id: WmeId) {
        let v = self.wm[&id].value.clone();
        // remove from WM indexes so the element no longer matches
        self.by_value.remove(&v);
        if let Some(part) = self.parts.get_mut(&v.first_atom()) {
            part.retain(|x| *x != id);
        }
        for pi in self.affected(&v) {
            self.rematch(pi);
        }
        self.wm.remove(&id);
    }

    fn real_assert(&mut self, v: Value) {
        let reassert = self.reassert_list.iter().any(|x| *x == v);
        let (id, new) = self.find_equal_wme(&v, true);
        let id = id.unwrap();
        if new {
            for pi in self.affected(&v) {
                self.rematch(pi);
            }
        } else if reassert {
            // MATCH 'OLD: every live instantiation using the element is renewed
            for pi in self.affected(&v) {
                let mut renew: Vec<Vec<WmeId>> =
                    self.matches[pi].iter().filter(|d| d.contains(&id)).cloned().collect();
                renew.sort();
                for d in renew {
                    let key = InstKey { prod: pi, data: d };
                    if let Some(pos) = self.conflict_set.iter().position(|k| *k == key) {
                        self.conflict_set.remove(pos);
                    }
                    self.conflict_set.insert(0, key);
                }
            }
        }
    }

    // ------------------------------------------------------------------
    // Conflict resolution

    fn order(&self, k: &InstKey) -> Vec<i64> {
        let mut t: Vec<i64> = k.data.iter().map(|id| self.wm[id].time).collect();
        t.sort_unstable_by(|a, b| b.cmp(a));
        t
    }

    /// CONFLICT-SET-COMPARE: true if x is at least as good as y.
    fn dominates(&self, x: &InstKey, y: &InstKey) -> bool {
        let (xo, yo) = (self.order(x), self.order(y));
        let mut i = 0;
        loop {
            match (xo.get(i), yo.get(i)) {
                (None, None) => break,
                (Some(_), None) => return true,
                (None, Some(_)) => return false,
                (Some(a), Some(b)) => {
                    if a > b {
                        return true;
                    }
                    if b > a {
                        return false;
                    }
                }
            }
            i += 1;
        }
        self.prods[x.prod].rating >= self.prods[y.prod].rating
    }

    fn conflict_resolution(&mut self) -> Option<InstKey> {
        let len = self.conflict_set.len() as i64;
        self.max_cs = self.max_cs.max(len);
        self.total_cs += len;
        if self.conflict_set.is_empty() {
            return None;
        }
        let mut best = 0;
        for i in 1..self.conflict_set.len() {
            if !self.dominates(&self.conflict_set[best], &self.conflict_set[i]) {
                best = i;
            }
        }
        if self.tie_warnings {
            let b = self.conflict_set[best].clone();
            for (i, k) in self.conflict_set.iter().enumerate() {
                if i != best && k.prod == b.prod && self.order(k) == self.order(&b) {
                    eprintln!("[tie] production #{} has equally ranked instantiations", self.prods[b.prod].serial);
                }
            }
        }
        Some(self.conflict_set.remove(best))
    }

    // ------------------------------------------------------------------
    // The recognize-act cycle (MAIN)

    pub fn main(&mut self) -> Stop {
        self.halt = false;
        loop {
            let dels = std::mem::take(&mut self.delete_list);
            for id in dels.iter() {
                self.real_deny(*id);
            }
            let adds = std::mem::take(&mut self.add_list);
            for v in adds {
                self.real_assert(v);
            }
            self.reassert_list.clear();
            if self.halt {
                self.out.terpri();
                self.out.princ_str("END -- EXPLICIT HALT");
                return Stop::Halt;
            }
            let inst = match self.conflict_resolution() {
                Some(i) => i,
                None => {
                    self.out.terpri();
                    self.out.princ_str("END -- NO PRODUCTION TRUE");
                    return Stop::NoProduction;
                }
            };
            self.fire(&inst);
            if self.exit_requested {
                return Stop::Exit;
            }
            if self.cycle_limit.is_some_and(|l| self.cycle_count >= l) {
                return Stop::Halt;
            }
        }
    }

    /// DO-START / CONTINUE
    pub fn start(&mut self, elems: Vec<Value>, keep: bool) -> Stop {
        self.add_list.clear();
        self.delete_list.clear();
        self.reassert_list.clear();
        if !keep {
            self.action_count = 0;
            self.cycle_count = 0;
        }
        for e in elems {
            self.reassert(e);
        }
        if !keep {
            let all: Vec<Value> = self.wm.values().map(|w| w.value.clone()).collect();
            for v in all {
                self.deny(v);
            }
        }
        self.main()
    }

    fn fire(&mut self, inst: &InstKey) {
        self.cycle_count += 1;
        let wmsize = self.wm.len() as i64;
        self.total_wm += wmsize;
        self.max_wm = self.max_wm.max(wmsize);
        self.segment = false;
        self.var_memory.clear();
        let p = &self.prods[inst.prod];
        let rhs = p.rhs.clone();
        let mut vars = HashSet::new();
        for x in &rhs {
            collect_syms(x, &mut vars);
        }
        self.rhs_vars = vars;
        self.bindings = self.bind_inst(inst.prod, &inst.data);
        if self.trace {
            eprintln!("[fire] #{} {:?}", p.serial, inst.data.iter().map(|id| self.wm[id].value.clone()).collect::<Vec<_>>());
        }
        for x in rhs.iter() {
            let vals = self.eval_elem(x);
            for v in vals {
                self.assert(v);
            }
            if self.exit_requested {
                return;
            }
        }
    }

    // ------------------------------------------------------------------
    // RHS evaluation (EVAL-ELEM, EVAL-LIST, FLATTEN)

    fn var_value(&mut self, s: Sym) -> Option<Value> {
        if let Some((_, v)) = self.var_memory.iter().find(|(k, _)| *k == s) {
            return Some(v.clone());
        }
        let name = s.name();
        if !name.starts_with('=') || !self.rhs_vars.contains(&s) {
            return None;
        }
        let root = Sym::intern(&name[1..]);
        let v = self.bindings.get(&root)?.clone();
        self.var_memory.insert(0, (s, v.clone()));
        Some(v)
    }

    pub fn eval_list(&mut self, elems: &[Value]) -> Vec<Value> {
        let mut out = Vec::new();
        for e in elems {
            let r = self.eval_elem(e);
            out.extend(r);
            if self.exit_requested {
                break;
            }
        }
        out
    }

    fn eval_elem(&mut self, elem: &Value) -> Vec<Value> {
        let sflag = self.segment;
        self.segment = false;
        match elem {
            Value::Sym(s) if &*s.name() == "!" => {
                self.segment = true;
                vec![]
            }
            Value::Int(_) | Value::Flo(_) => flatten(elem.clone(), sflag),
            Value::Sym(s) => {
                let v = self.var_value(*s).unwrap_or_else(|| elem.clone());
                flatten(v, sflag)
            }
            Value::List(l) if l.is_empty() => {
                let v = self.var_value(Sym::intern("NIL")).unwrap_or_else(Value::nil);
                flatten(v, sflag)
            }
            Value::List(l) => {
                if let Some(f) = l[0].as_sym() {
                    if is_rhs_fn(&f.name()) {
                        let vals = self.call_rhs(f, &l[1..]);
                        if sflag {
                            return vals.into_iter().flat_map(|v| flatten(v, true)).collect();
                        }
                        return vals;
                    }
                }
                let v = Value::list(self.eval_list(l));
                flatten(v, sflag)
            }
        }
    }

    fn call_rhs(&mut self, f: Sym, args: &[Value]) -> Vec<Value> {
        let name = f.name();
        match &*name {
            "<WRITE>" => {
                self.out.terpri();
                let vals = self.eval_list(args);
                self.printlinec(&vals);
                vec![]
            }
            "<WRITE&>" => {
                let vals = self.eval_list(args);
                self.printlinec(&vals);
                vec![]
            }
            "<ADD>" => {
                for v in self.eval_list(args) {
                    self.assert(v);
                }
                vec![]
            }
            "<DELETE>" => {
                for v in self.eval_list(args) {
                    self.deny(v);
                }
                vec![]
            }
            "<REASSERT>" => {
                for v in self.eval_list(args) {
                    self.reassert(v);
                }
                vec![]
            }
            "<NULL>" => {
                self.eval_list(args);
                vec![]
            }
            "<QUOTE>" => args.to_vec(),
            "<HALT>" => {
                self.halt = true;
                args.to_vec()
            }
            "<EVAL>" => {
                let once = self.eval_list(args);
                self.eval_list(&once)
            }
            "<BIND>" => {
                let a = self.eval_list(args);
                match a.len() {
                    0 => self.last_genbind += 1,
                    1 => {
                        self.last_genbind += 1;
                        if let Some(s) = a[0].as_sym() {
                            self.var_memory.insert(0, (s, Value::Int(self.last_genbind)));
                        }
                    }
                    _ => {
                        if let Some(s) = a[0].as_sym() {
                            self.var_memory.insert(0, (s, a[1].clone()));
                        }
                        return vec![a[1].clone()];
                    }
                }
                vec![Value::Int(self.last_genbind)]
            }
            "<READ>" => self.ops_read(),
            // USER.LSP arithmetic
            "<+>" | "<->" | "<*>" | "<//>" | "<^>" => {
                let a = self.eval_list(args);
                vec![arith(&name, &a)]
            }
            // Haunt's own RHS functions (HAUNT.LSP)
            "<RAN>" => vec![Value::Int(self.rng.random(9))],
            "<WRONG>" => self.sentence(Sym::intern("BAD-INPUT-ATN")),
            "<SENTENCE>" => match args.first().and_then(|a| a.as_sym()) {
                Some(s) => self.sentence(s),
                None => vec![],
            },
            "<TIME-INCR>" => {
                let a = self.eval_list(args);
                vec![time_incr(&a)]
            }
            "<CAPTOSM>" => {
                let a = self.eval_list(args);
                a.iter().map(captosm).collect()
            }
            "<EXIT>" => {
                self.out.flush();
                self.exit_requested = true;
                vec![]
            }
            _ => {
                // declared but undefined (<SAV>): MacLisp would signal an
                // error, which Haunt turns into <EXIT>
                self.exit_requested = true;
                vec![]
            }
        }
    }

    /// PRINTLINEC: each value preceded by a space, printed with PRINC.
    fn printlinec(&mut self, vals: &[Value]) {
        for v in vals {
            self.out.princ_str(" ");
            self.out.princ(v);
        }
    }

    // ------------------------------------------------------------------
    // <SENTENCE>: random phrase generator from HAUNT.LSP

    fn sentence(&mut self, table: Sym) -> Vec<Value> {
        let t = self.globals.get(&table).cloned().unwrap_or_else(Value::nil);
        let tin = self.tin(&t);
        let mut parts = Vec::new();
        flatn(&tin, &mut parts);
        if parts.is_empty() {
            return vec![Value::sym("")];
        }
        let mut s = String::new();
        let first = capitalize(&parts[0]);
        s.push_str(&explodec(&first));
        for p in &parts[1..] {
            s.push_str(&explodec(p));
        }
        let s: String = s.chars().filter(|c| *c != '|').collect();
        vec![Value::sym(&s)]
    }

    fn tin(&mut self, wt: &Value) -> Value {
        match wt {
            Value::List(l) if !l.is_empty() => {
                if let Value::Int(n) = l[0] {
                    let k = self.rng.random(n) as usize;
                    let choice = l.get(1 + k).cloned().unwrap_or_else(Value::nil);
                    self.tin(&choice)
                } else {
                    let mut out = Vec::with_capacity(l.len());
                    for x in l.iter() {
                        out.push(self.tin(x));
                    }
                    Value::list(out)
                }
            }
            _ => wt.clone(),
        }
    }

    // ------------------------------------------------------------------
    // <READ>: Haunt's OPS-READ** and OPS4's OPS-READ*

    fn ops_read(&mut self) -> Vec<Value> {
        self.draw_automap();
        self.out.terpri();
        self.read_line.clear();
        self.ops_read_star()
    }

    /// A copy of the game as it stands, with no input, no hooks and its
    /// output thrown away: for trying a move without making it.
    fn probe_copy(&self) -> Engine {
        let mut out = Out::new();
        out.capture = Some(Vec::new());
        Engine {
            prods: self.prods.clone(),
            wm: self.wm.clone(),
            parts: self.parts.clone(),
            by_value: self.by_value.clone(),
            next_id: self.next_id,
            action_count: self.action_count,
            cycle_count: 0,
            conflict_set: self.conflict_set.clone(),
            matches: self.matches.clone(),
            index: self.index.clone(),
            any_index: self.any_index.clone(),
            add_list: self.add_list.clone(),
            delete_list: self.delete_list.clone(),
            reassert_list: self.reassert_list.clone(),
            halt: false,
            out,
            rng: self.rng.clone(),
            globals: self.globals.clone(),
            var_memory: Vec::new(),
            bindings: HashMap::new(),
            rhs_vars: HashSet::new(),
            segment: false,
            last_genbind: self.last_genbind,
            read_line: Vec::new(),
            input: Box::new(|| None),
            place_hook: None,
            status_hook: None,
            automap: None,
            map_hook: None,
            trace: false,
            tie_warnings: false,
            exit_requested: false,
            cycle_limit: Some(400),
            total_wm: 0,
            max_wm: 0,
            total_cs: 0,
            max_cs: 0,
        }
    }

    /// The directions (N S E W U D) that would take the player somewhere
    /// else right now, found by trying each one on a copy of the game.  The
    /// copy is called while the READ production is firing, after it has
    /// deleted the clock; with no clock READ cannot fire again, so the copy
    /// runs the move and its consequences and then stops.
    pub fn open_directions(&self) -> Vec<char> {
        let Some(here) = self.current_place() else { return Vec::new() };
        let mut open = Vec::new();
        for d in ['N', 'S', 'E', 'W', 'U', 'D'] {
            let mut e = self.probe_copy();
            e.assert(Value::list(vec![Value::sym("INPUT"), Value::sym(&d.to_string())]));
            let _ = e.main();
            if let Some(p) = e.current_place() {
                if p != here && !e.wm.values().any(|w| is_death(&w.value)) {
                    open.push(d);
                }
            }
        }
        open
    }

    fn draw_automap(&mut self) {
        let text = String::from_utf8_lossy(&self.out.recent).into_owned();
        self.out.recent.clear();
        let Some(mut map) = self.automap.take() else { return };
        let moved = map.observe(&self.wm, &text);
        let console = map.console && moved;
        if console || self.map_hook.is_some() {
            let mut view = map.view();
            if let Some(v) = view.as_mut() {
                v.open = self.open_directions();
                if console {
                    if self.out.charpos > 0 {
                        self.out.terpri();
                    }
                    for line in crate::automap::render_text(v).lines() {
                        self.out.princ_str(line);
                        self.out.terpri();
                    }
                }
            }
            if let Some(h) = self.map_hook.as_mut() {
                h(view);
            }
        }
        self.automap = Some(map);
    }

    /// The newest (PLACE ...) element in working memory, as upper-case text.
    pub fn current_place(&self) -> Option<String> {
        self.wm
            .values()
            .filter(|w| w.value.as_list().map_or(false, |l| !l.is_empty() && l[0].is_sym_named("PLACE")))
            .max_by_key(|w| w.time)
            .map(|w| {
                let l = w.value.as_list().unwrap();
                l[1..].iter().map(|v| format!("{:?}", v)).collect::<Vec<_>>().join(" ").to_uppercase()
            })
    }

    /// All working-memory elements whose first atom is `first`, newest first, as text.
    pub fn elements(&self, first: &str) -> Vec<String> {
        let mut v: Vec<&Wme> = self
            .wm
            .values()
            .filter(|w| w.value.as_list().map_or(false, |l| !l.is_empty() && l[0].is_sym_named(first)))
            .collect();
        v.sort_by_key(|w| -w.time);
        v.iter()
            .map(|w| w.value.as_list().unwrap()[1..].iter().map(|x| format!("{:?}", x)).collect::<Vec<_>>().join(" "))
            .collect()
    }

    fn next_char(&mut self) -> Option<u8> {
        if self.read_line.is_empty() {
            self.out.princ_str("*");
            self.out.flush();
            if self.status_hook.is_some() {
                let time = self.elements("TIME").into_iter().find_map(|t| t.strip_prefix("IS ").map(|x| x.to_string())).unwrap_or_default();
                let score = self.elements("SCORE").first().and_then(|x| x.parse().ok()).unwrap_or(0);
                if let Some(h) = self.status_hook.as_mut() {
                    h(time, score);
                }
            }
            if self.place_hook.is_some() {
                let p = self.current_place().unwrap_or_default();
                if let Some(h) = self.place_hook.as_mut() {
                    h(p);
                }

            }
            let line = (self.input)()?;
            let mut inl: Vec<u8> = Vec::new();
            for b in line.bytes() {
                match b {
                    127 | 8 => {
                        inl.pop();
                    }
                    21 => inl.clear(),
                    b'|' | b'\'' => {}
                    c if c < 27 => {}
                    c => inl.push(c),
                }
            }
            inl.push(26);
            self.read_line = inl;
        }
        Some(self.read_line.remove(0))
    }

    fn ops_read_star(&mut self) -> Vec<Value> {
        let mut result = Vec::new();
        let mut ident: Vec<u8> = Vec::new();
        let mut ch: u8 = 0;
        loop {
            let last = ch;
            ch = match self.next_char() {
                Some(c) => c,
                None => {
                    self.exit_requested = true;
                    self.out.flush();
                    return result;
                }
            };
            let flush_ident = |ident: &mut Vec<u8>, result: &mut Vec<Value>| {
                if !ident.is_empty() {
                    result.push(readlist(ident));
                    ident.clear();
                }
            };
            if ch == b'.' && last.is_ascii_digit() {
                ident.push(ch);
            } else if [32u8, 9, 10, 11, 12, 13].contains(&ch) {
                flush_ident(&mut ident, &mut result);
            } else if [33u8, 34, 44, 46, 47, 58, 59, 63, 91, 93].contains(&ch) {
                flush_ident(&mut ident, &mut result);
                result.push(Value::sym(&(ch as char).to_string()));
            } else if ch == b'(' {
                flush_ident(&mut ident, &mut result);
                let sub = self.ops_read_star();
                result.push(Value::list(sub));
                if self.exit_requested {
                    return result;
                }
            } else if ch == 26 || ch == b')' {
                flush_ident(&mut ident, &mut result);
                return result;
            } else {
                ident.push(ch);
            }
        }
    }

    /// PRINT-TIMES (and PM-SIZE).  The network sizes are those of the
    /// 1982 image; the token-memory and timing lines describe OPS4's Rete
    /// and the PDP-10, so they are reported for this engine instead.
    pub fn print_times(&mut self, seconds: f64) {
        let cc = self.cycle_count as f64 + 1.0e-20;
        let ac = self.action_count as f64 + 1.0e-20;
        let lines = [
            format!("{} productions (6091 / 17945 nodes) (1817 / 11221 features)", self.prods.len()),
            format!("{} firings ({} RHS actions)", self.cycle_count, self.action_count),
            format!("{} mean working memory size ({} maximum)", lisp_float(self.total_wm as f64 / cc), self.max_wm),
            format!("{} mean conflict set size ({} maximum)", lisp_float(self.total_cs as f64 / cc), self.max_cs),
            format!(
                "{} seconds ({} msec per firing) ({} msec per action)",
                lisp_float(seconds),
                lisp_float(seconds * 1000.0 / cc),
                lisp_float(seconds * 1000.0 / ac)
            ),
        ];
        self.out.terpri();
        for l in lines.iter() {
            self.out.princ_str(" ");
            self.out.princ_str(l);
            self.out.terpri();
        }
    }
}

/// Flonum printing in the style of MacLisp: always a decimal point,
/// about nine significant digits, no trailing zeros.
fn lisp_float(x: f64) -> String {
    if x == x.trunc() && x.abs() < 1e9 {
        return format!("{:.1}", x);
    }
    let digits = 9i32 - (x.abs().log10().floor() as i32) - 1;
    let s = format!("{:.*}", digits.clamp(1, 12) as usize, x);
    let s = s.trim_end_matches('0');
    if s.ends_with('.') { format!("{}0", s) } else { s.to_string() }
}

// ----------------------------------------------------------------------
// Matcher

struct Matcher<'a> {
    eng: &'a Engine,
    env: Vec<(Sym, Value)>,
    pending: Vec<(Sym, VarKind, Value)>,
}

fn var_test(kind: VarKind, eqv: &Value, other: &Value) -> bool {
    match kind {
        VarKind::Eq => eqv == other,
        VarKind::Ne => eqv != other,
        VarKind::Le => match (num(eqv), num(other)) {
            (Some(g), Some(l)) => !(g < l),
            _ => false,
        },
        VarKind::Ge => match (num(eqv), num(other)) {
            (Some(l), Some(g)) => !(g < l),
            _ => false,
        },
    }
}

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Int(i) => Some(*i as f64),
        Value::Flo(x) => Some(*x),
        _ => None,
    }
}

fn pred(name: &str, args: &[Value], elm: &Value) -> bool {
    let a0 = args.first().and_then(num);
    let e = num(elm);
    match name {
        "<ANY>" => args.iter().any(|a| a == elm),
        "<NOTANY>" => !args.iter().any(|a| a == elm),
        "<<" | "<LT>" => matches!((e, a0), (Some(x), Some(c)) if x < c),
        ">>" | "<GT>" => matches!((e, a0), (Some(x), Some(c)) if x > c),
        "<=" => matches!((e, a0), (Some(x), Some(c)) if !(x > c)),
        ">=" => matches!((e, a0), (Some(x), Some(c)) if !(x < c)),
        "<TYPE>" => args.iter().any(|t| match t.as_sym().map(|s| s.name()) {
            Some(n) if &*n == "ATOM" => elm.is_atom(),
            Some(n) if &*n == "LIST" => !elm.is_atom(),
            Some(n) if &*n == "NUMBER" => elm.is_number(),
            Some(n) if &*n == "SYMBOL" => elm.is_atom() && !elm.is_number(),
            _ => false,
        }),
        _ => false,
    }
}

impl<'a> Matcher<'a> {
    fn lookup(&self, s: Sym) -> Option<&Value> {
        self.env.iter().rev().find(|(k, _)| *k == s).map(|(_, v)| v)
    }

    /// Match one pattern against a value; on failure the caller restores
    /// env/pending lengths.
    fn pat(&mut self, p: &Pat, v: &Value) -> bool {
        match p {
            Pat::Const(c) => c == v,
            Pat::DontCare => true,
            Pat::Var(VarKind::Eq, s) => {
                if let Some(b) = self.lookup(*s) {
                    return b == v;
                }
                // check deferred #/</> tests waiting for this binding
                for (ps, k, pv) in self.pending.iter() {
                    if ps == s && !var_test(*k, v, pv) {
                        return false;
                    }
                }
                self.env.push((*s, v.clone()));
                true
            }
            Pat::Var(kind, s) => {
                if let Some(b) = self.lookup(*s) {
                    var_test(*kind, b, v)
                } else {
                    self.pending.push((*s, *kind, v.clone()));
                    true
                }
            }
            Pat::Pred(f, args) => pred(&f.name(), args, v),
            Pat::And(ps) => ps.iter().all(|q| self.pat(q, v)),
            Pat::List { items, seg } => {
                let l = match v {
                    Value::List(l) if !l.is_empty() => l.clone(),
                    _ => return false,
                };
                match seg {
                    None => {
                        if l.len() != items.len() {
                            return false;
                        }
                    }
                    Some(_) => {
                        if l.len() < items.len() {
                            return false;
                        }
                    }
                }
                for (q, x) in items.iter().zip(l.iter()) {
                    if !self.pat(q, x) {
                        return false;
                    }
                }
                if let Some(sp) = seg {
                    let tail = Value::List(Rc::new(l[items.len()..].to_vec()));
                    if !self.pat(sp, &tail) {
                        return false;
                    }
                }
                true
            }
        }
    }

    /// Enumerate matches of a condition list; `data` collects the ids of
    /// the elements matched by positive top-level conditions.
    fn conds(&mut self, cs: &[Cond], i: usize, data: &mut Vec<WmeId>, emit: &mut dyn FnMut(&[WmeId])) {
        if i == cs.len() {
            emit(data);
            return;
        }
        match &cs[i] {
            Cond::Pos(p) => {
                for id in self.eng.candidates(p) {
                    let v = &self.eng.wm[&id].value;
                    let (el, pl) = (self.env.len(), self.pending.len());
                    if self.pat(p, v) {
                        data.push(id);
                        self.conds(cs, i + 1, data, emit);
                        data.pop();
                    }
                    self.env.truncate(el);
                    self.pending.truncate(pl);
                }
            }
            Cond::Neg(group) => {
                let (el, pl) = (self.env.len(), self.pending.len());
                let blocked = self.exists(group, 0);
                self.env.truncate(el);
                self.pending.truncate(pl);
                if !blocked {
                    self.conds(cs, i + 1, data, emit);
                }
            }
        }
    }

    /// Does the condition list have any match under the current bindings?
    fn exists(&mut self, cs: &[Cond], i: usize) -> bool {
        if i == cs.len() {
            return true;
        }
        match &cs[i] {
            Cond::Pos(p) => {
                for id in self.eng.candidates(p) {
                    let v = &self.eng.wm[&id].value;
                    let (el, pl) = (self.env.len(), self.pending.len());
                    let ok = self.pat(p, v) && self.exists(cs, i + 1);
                    self.env.truncate(el);
                    self.pending.truncate(pl);
                    if ok {
                        return true;
                    }
                }
                false
            }
            Cond::Neg(group) => {
                let (el, pl) = (self.env.len(), self.pending.len());
                let blocked = self.exists(group, 0);
                self.env.truncate(el);
                self.pending.truncate(pl);
                !blocked && self.exists(cs, i + 1)
            }
        }
    }

    /// Re-match with the positive conditions fixed to given elements, to
    /// recover the variable bindings for the RHS.
    fn conds_fixed(&mut self, cs: &[Cond], i: usize, data: &[WmeId], emit: &mut dyn FnMut(&[(Sym, Value)])) {
        if i == cs.len() {
            let env = self.env.clone();
            emit(&env);
            return;
        }
        match &cs[i] {
            Cond::Pos(p) => {
                let id = data[0];
                let v = self.eng.wm[&id].value.clone();
                let (el, pl) = (self.env.len(), self.pending.len());
                if self.pat(p, &v) {
                    self.conds_fixed(cs, i + 1, &data[1..], emit);
                }
                self.env.truncate(el);
                self.pending.truncate(pl);
            }
            Cond::Neg(_) => self.conds_fixed(cs, i + 1, data, emit),
        }
    }
}

fn collect_keys(cs: &[Cond], keys: &mut Vec<Value>, any: &mut bool) {
    for c in cs {
        match c {
            Cond::Pos(p) => match crate::compile::key_of(p) {
                Some(k) => keys.push(k),
                None => *any = true,
            },
            Cond::Neg(g) => collect_keys(g, keys, any),
        }
    }
}

fn collect_syms(v: &Value, out: &mut HashSet<Sym>) {
    match v {
        Value::Sym(s) => {
            out.insert(*s);
        }
        Value::List(l) => {
            for x in l.iter() {
                collect_syms(x, out)
            }
        }
        _ => {}
    }
}

fn is_rhs_fn(name: &str) -> bool {
    matches!(
        name,
        "<READ>" | "<WRITE>" | "<WRITE&>" | "<ADD>" | "<DELETE>" | "<REASSERT>" | "<NULL>" | "<EXCISE>"
            | "<BUILD>" | "<READP>" | "<BIND>" | "<QUOTE>" | "<HALT>" | "<EVAL>"
            | "<+>" | "<->" | "<*>" | "<//>" | "<^>"
            | "<WRONG>" | "<RAN>" | "<SAV>" | "<EXIT>" | "<TIME-INCR>" | "<SENTENCE>" | "<CAPTOSM>"
    )
}

/// FLATTEN: with the segment flag a list is spliced, NIL vanishes.
fn flatten(v: Value, flag: bool) -> Vec<Value> {
    if !flag {
        return vec![v];
    }
    match v {
        Value::List(l) => l.iter().cloned().collect(),
        other => vec![other],
    }
}

fn arith(op: &str, a: &[Value]) -> Value {
    let all_int = a.iter().all(|x| matches!(x, Value::Int(_)));
    let nums: Vec<f64> = a.iter().map(|x| num(x).unwrap_or(0.0)).collect();
    if all_int {
        let ints: Vec<i64> = a.iter().map(|x| if let Value::Int(i) = x { *i } else { 0 }).collect();
        let r = match op {
            "<+>" => ints.iter().sum(),
            "<*>" => ints.iter().product(),
            "<->" => {
                if ints.len() == 1 { -ints[0] } else { ints[0] - ints[1..].iter().sum::<i64>() }
            }
            "<//>" => ints.iter().skip(1).fold(*ints.first().unwrap_or(&1), |acc, d| if *d != 0 { acc / d } else { acc }),
            _ => {
                if ints.len() == 2 && ints[1] >= 0 { ints[0].pow(ints[1] as u32) } else { 0 }
            }
        };
        return Value::Int(r);
    }
    let r = match op {
        "<+>" => nums.iter().sum(),
        "<*>" => nums.iter().product(),
        "<->" => {
            if nums.len() == 1 { -nums[0] } else { nums[0] - nums[1..].iter().sum::<f64>() }
        }
        "<//>" => nums.iter().skip(1).fold(*nums.first().unwrap_or(&1.0), |acc, d| acc / d),
        _ => nums[0].powf(*nums.get(1).unwrap_or(&1.0)),
    };
    Value::Flo(r)
}

fn explodec(v: &Value) -> String {
    crate::printer::princ_string(v)
}

/// CAPITALIZE from HAUNT.LSP: if the second character is lower case,
/// subtract 32 from the first.
fn capitalize(v: &Value) -> Value {
    let s = explodec(v);
    let b = s.as_bytes();
    if b.len() >= 2 && b[1] > 96 && b[1] < 123 {
        let mut nb = b.to_vec();
        nb[0] = nb[0].wrapping_sub(32);
        return Value::sym(&String::from_utf8_lossy(&nb));
    }
    v.clone()
}

fn flatn(v: &Value, out: &mut Vec<Value>) {
    match v {
        Value::List(l) => {
            for x in l.iter() {
                flatn(x, out)
            }
        }
        other => out.push(other.clone()),
    }
}

/// <TIME-INCR> from HAUNT.LSP: HH:MM plus minutes.
fn time_incr(a: &[Value]) -> Value {
    let t = a.first().map(explodec).unwrap_or_default();
    let c: Vec<char> = t.chars().collect();
    let two = |x: Option<&char>, y: Option<&char>| -> i64 {
        let s: String = [x, y].iter().filter_map(|c| c.copied()).collect();
        s.parse::<i64>().unwrap_or(0)
    };
    let mut d1 = two(c.first(), c.get(1));
    let mut d2 = two(c.get(3), c.get(4));
    let inc = a.get(1).and_then(num).unwrap_or(0.0) as i64;
    d2 += inc;
    let i1 = d2 / 60;
    d2 %= 60;
    d1 = (d1 + i1) % 24;
    Value::sym(&format!("{:02}:{:02}", d1, d2))
}

/// <CAPTOSM>: the printed form, with A-Z lowered.
fn captosm(v: &Value) -> Value {
    let s = crate::printer::prin1_string(v);
    // READLIST inside |...| drops the slashes PRIN1 added
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '/' {
            if let Some(n) = it.next() {
                out.push(n.to_ascii_lowercase());
            }
        } else {
            out.push(c.to_ascii_lowercase());
        }
    }
    Value::sym(&out)
}

/// READLIST of an identifier typed by the player.
fn readlist(chars: &[u8]) -> Value {
    let s: String = chars.iter().map(|&c| (c as char).to_ascii_uppercase()).collect();
    if let Some(n) = crate::reader::parse_number(&s) {
        return n;
    }
    if s == "NIL" {
        return Value::nil();
    }
    Value::sym(&s)
}

/// The atoms that mark a death in progress (DIE, ODIE, BDIE).
fn is_death(v: &Value) -> bool {
    v.is_sym_named("DIE") || v.is_sym_named("ODIE") || v.is_sym_named("BDIE")
}
