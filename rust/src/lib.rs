//! HAUNT 4.6.1 by John E. Laird, running on a Rust port of Forgy's OPS4
//! interpreter.  The productions are John's 1982 source files, embedded
//! unchanged, plus the 4.6.1 rules in lisp/haunt461.mps.

pub mod automap;
pub mod compile;
pub mod engine;
pub mod hint;
mod solution;
pub mod printer;
pub mod reader;
pub mod rng;
pub mod rng_state;
pub mod value;

use engine::Engine;
use value::Value;

const SOURCES: [(&str, &str); 4] = [
    ("hauntp.mps", include_str!("../lisp/hauntp.mps")),
    ("haunth.mps", include_str!("../lisp/haunth.mps")),
    ("haunto.mps", include_str!("../lisp/haunto.mps")),
    ("hauntb.mps", include_str!("../lisp/hauntb.mps")),
];
const TLIST: &str = include_str!("../lisp/tlist.lsp");
/// New rules for 4.6.1 (original or easy mode), loaded after the 1982 files.
const ADDITIONS: [(&str, &str); 1] = [("haunt461.mps", include_str!("../lisp/haunt461.mps"))];

/// Changes to the 1982 source (bug fixes and the version banner), applied as text edits when the source is
/// loaded (the files in lisp/ stay as John wrote them).  `--1982` skips them.
const FIXES: [(&str, &str, &str, &str); 2] = [(
    "hauntp.mps",
    "Production #17: `& =Q` followed the <NOT>, so OPS4 compiled `&` and `=Q` \
     as separate condition elements and the rule could never fire.  The \
     binding belongs on the second INPUT element.",
    " (INPUT =X =Y =N THEN ! =Z)\n (<not> (INPUT =X  then =N THEN ! =Z))\n  & =Q (TIME IS =W) -->",
    " (INPUT =X =Y =N THEN ! =Z) & =Q\n (<not> (INPUT =X  then =N THEN ! =Z))\n  (TIME IS =W) -->",
), (
    "haunto.mps",
    "Start-up banner names this version.",
    "|This is HAUNT. Version 4.6|",
    "|This is HAUNT. Version 4.6.1 [12//2026 - Ops4 (Rust)]|",
)];

pub fn load_productions(fixes: bool) -> Vec<compile::Production> {
    let ctx = compile::Ctx::new();
    let mut prods = Vec::new();
    let extra: &[(&str, &str)] = if fixes { &ADDITIONS } else { &[] };
    for (file, text) in SOURCES.iter().chain(extra.iter()) {
        let mut text = text.replace("\r\n", "\n");
        if fixes {
            for (f, _why, old, new) in FIXES.iter() {
                if f == file {
                    assert!(text.contains(old), "fix for {} no longer applies", f);
                    text = text.replacen(old, new, 1);
                }
            }
        }
        for form in reader::read_all(&text) {
            let items = match form.as_list() {
                Some(l) if !l.is_empty() && l[0].is_sym_named("SYSTEM") => l[1..].to_vec(),
                _ => continue,
            };
            let mut i = 0;
            while i < items.len() {
                let (name, matrix) = if items[i].is_atom() {
                    i += 1;
                    (items[i - 1].as_sym(), items.get(i).cloned())
                } else {
                    (None, Some(items[i].clone()))
                };
                i += 1;
                let Some(matrix) = matrix else { break };
                let serial = prods.len() + 1;
                match compile::compile(&ctx, serial, name, &matrix) {
                    Ok(p) => prods.push(p),
                    Err(e) => eprintln!("{}: production {}: {}", file, serial, e),
                }
            }
        }
    }
    prods
}

pub fn load_globals(eng: &mut Engine) {
    for form in reader::read_all(TLIST) {
        if let Some(l) = form.as_list() {
            if l.len() == 3 && l[0].is_sym_named("SETQ") {
                if let (Some(name), Some(q)) = (l[1].as_sym(), l[2].as_list()) {
                    if q.len() == 2 && q[0].is_sym_named("QUOTE") {
                        eng.globals.insert(name, q[1].clone());
                    }
                }
            }
        }
    }
}


/// Build the world and warm the random numbers, exactly as (BEGIN) did,
/// leaving the engine ready for (CONTINUE 'XYZZY) once `input` is set.
pub fn new_game(fixes: bool, seconds: Option<u64>) -> Engine {
    let prods = load_productions(fixes);
    let mut eng = Engine::new(prods);
    load_globals(&mut eng);
    // (BEGIN), first half: (START 'START) builds the world.  This ran
    // before the original image was saved, so its output was never seen.
    eng.out.capture = Some(Vec::new());
    eng.start(vec![Value::sym("QUOTE"), Value::sym("START")], false);
    eng.out.flush();
    eng.out.capture = None;
    eng.out.charpos = 0;
    // (DO X (CADDR (STATUS DAYTIME)) (1- X) (< X 0.) (RANDOM))
    let secs = seconds.unwrap_or_else(|| {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        t % 60
    });
    for _ in 0..=secs {
        eng.rng.next_word();
    }
    eng
}

/// Start (or resume) play: (CONTINUE 'XYZZY).
pub fn play(eng: &mut Engine) -> engine::Stop {
    eng.start(vec![Value::sym("QUOTE"), Value::sym("XYZZY")], true)
}
