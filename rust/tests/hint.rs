//! The gammax guide finishes the game from every start second, and gets a
//! wandering player back on track.
use haunt::hint::Guide;
use std::cell::RefCell;
use std::rc::Rc;

/// `detours`: (text the game just printed, command to type instead of the hint), each used once
fn play(seconds: u64, detours: &'static [(&'static str, &'static str)]) -> String {
    let mut eng = haunt::new_game(true, Some(seconds));
    let guide = Rc::new(RefCell::new(Guide::new()));
    let place = Rc::new(RefCell::new(String::new()));
    let log = Rc::new(RefCell::new(String::new()));
    let (g1, g2, p1, p2, l1) = (guide.clone(), guide.clone(), place.clone(), place.clone(), log.clone());
    eng.out.sink = Some(Box::new(move |b: &[u8]| {
        let s = String::from_utf8_lossy(b).to_string();
        g1.borrow_mut().output(&s);
        l1.borrow_mut().push_str(&s);
    }));
    eng.place_hook = Some(Box::new(move |p: String| *p1.borrow_mut() = p));
    let mut turn = 0;
    let mut used = vec![false; detours.len()];
    let mut seen = 0usize;
    let l2 = log.clone();
    eng.input = Box::new(move || {
        turn += 1;
        if turn > 500 {
            return None;
        }
        let pl = p2.borrow().clone();
        let mut g = g2.borrow_mut();
        let all = l2.borrow().clone();
        let fresh = all[seen..].to_string();
        seen = all.len();
        let d = (0..detours.len()).find(|&k| !used[k] && fresh.contains(detours[k].0));
        let cmd = match d {
            Some(k) => {
                used[k] = true;
                detours[k].1.to_string()
            }
            None => g.hint(&pl),
        };
        g.typed(&cmd, &pl);
        Some(cmd)
    });
    let _ = haunt::play(&mut eng);
    eng.out.flush();
    let s = log.borrow().clone();
    s
}

#[test]
fn solves_every_start_second() {
    for s in 0..60 {
        let t = play(s, &[]);
        assert!(t.contains("Your final score is 120"), "second {}: {}", s, &t[t.len().saturating_sub(400)..]);
    }
}

#[test]
fn recovers_from_detours() {
    // wander off the route in several places, inside and out
    let t = play(5, &[
        ("Correct!!", "e"),                      // wander on the driveway
        ("inner foyer", "w"),                    // into the closet
        ("You now own chair", "s"),              // back to the foyer
        ("POOF!!!", "w"),                        // off along the front walk
        ("Luckily you land on the mattress", "s"),
    ]);
    assert!(t.contains("You are in a large closet"), "the detour into the closet did not happen");
    assert!(t.contains("Your final score is 120"), "{}", &t[t.len().saturating_sub(600)..]);
}
