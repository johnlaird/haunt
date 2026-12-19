//! HAUNT 4.6.1 by John E. Laird, running on a Rust port of Forgy's OPS4
//! interpreter.  The game itself is in the library (src/lib.rs).

use haunt::engine::Stop;
use std::io::BufRead;

fn usage() {
    println!(
        "HAUNT -- John E. Laird's adventure, version 4.6 (6-21-82), on a Rust OPS4.\n\
         \n\
         usage: haunt [options]\n\
         \x20 -s, --seconds N   seed the random numbers as if started N seconds past the minute\n\
         \x20                   (default: the current second, as the original did)\n\
         \x20 --1982            run the 1982 game exactly: no bug fixes, no easy mode\n\
         \x20 --rules           list the productions and exit\n\
         \x20 --trace           report each production firing on stderr\n\
         \x20 --solve           play by itself using the built-in solution (gammax)\n\
         \x20 --map             draw a map of the area you are in at every new place\n\
         \x20 --places          report the PLACE element on stderr before each command\n\
         \x20 --ties            warn on stderr when conflict resolution has to break a tie\n\
         \x20 -h, --help        this text"
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut seconds: Option<u64> = None;
    let mut trace = false;
    let mut ties = false;
    let mut list_rules = false;
    let mut fixes = true;
    let mut places = false;
    let mut map = false;
    let mut solve = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                usage();
                return;
            }
            "-s" | "--seconds" if i + 1 < args.len() => {
                i += 1;
                seconds = args[i].parse().ok();
            }
            "--trace" => trace = true,
            "--ties" => ties = true,
            "--rules" => list_rules = true,
            "--1982" => fixes = false,
            "--places" => places = true,
            "--map" => map = true,
            "--solve" => solve = true,
            other => {
                eprintln!("unknown option {}", other);
                usage();
                std::process::exit(2);
            }
        }
        i += 1;
    }

    if list_rules {
        let prods = haunt::load_productions(fixes);
        for p in &prods {
            println!("#{} rating {} {:?}", p.serial, p.rating, p.source);
        }
        return;
    }
    let mut eng = haunt::new_game(fixes, seconds);
    if map {
        let mut m = haunt::automap::AutoMap::new();
        m.console = true;
        eng.automap = Some(m);
    }
    eng.trace = trace;
    eng.tie_warnings = ties;
    if places {
        eng.place_hook = Some(Box::new(|p: String| eprintln!("[place] {}", p)));
    }

    if solve {
        // play by itself, taking the gammax hint every turn (a test of the guide)
        use std::cell::RefCell;
        use std::rc::Rc;
        let guide = Rc::new(RefCell::new(haunt::hint::Guide::new()));
        let place = Rc::new(RefCell::new(String::new()));
        let (g1, g2, p1, p2) = (guide.clone(), guide.clone(), place.clone(), place.clone());
        eng.out.sink = Some(Box::new(move |b: &[u8]| {
            let s = String::from_utf8_lossy(b);
            print!("{}", s);
            g1.borrow_mut().output(&s);
        }));
        eng.place_hook = Some(Box::new(move |p: String| *p1.borrow_mut() = p));
        let mut turns = 0;
        eng.input = Box::new(move || {
            turns += 1;
            if turns > 400 {
                return None;
            }
            let pl = p2.borrow().clone();
            let mut g = g2.borrow_mut();
            let cmd = g.hint(&pl);
            g.typed(&cmd, &pl);
            println!("{}", cmd);
            Some(cmd)
        });
        let _ = haunt::play(&mut eng);
        eng.out.flush();
        return;
    }
    let stdin = std::io::stdin();
    eng.input = Box::new(move || {
        let mut line = String::new();
        match stdin.lock().read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(line.trim_end_matches(['\n', '\r']).to_string()),
        }
    });

    // (CONTINUE 'XYZZY)
    let t0 = std::time::Instant::now();
    let stop = haunt::play(&mut eng);
    if let Stop::NoProduction | Stop::Halt = stop {
        eng.print_times(t0.elapsed().as_secs_f64());
    }
    eng.out.flush();
}
