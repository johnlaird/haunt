//! Each tests/golden/NAME.in was played on the original HAUNT.EXE (the
//! 1982 core image on a PDP-10 emulator, clock set to 22:00:00) and its
//! output saved as NAME.out.  This port, seeded the same way, must
//! reproduce every byte when run with --1982 (no later bug fixes).

use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn transcripts_match_original() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden");
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map_or(false, |x| x == "in"))
        .collect();
    names.sort();
    assert!(!names.is_empty());
    let mut failures = Vec::new();
    for inp in &names {
        let expected = std::fs::read(inp.with_extension("out")).unwrap();
        let input = std::fs::read(inp).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_haunt"))
            .args(["-s", "0", "--1982"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(&input).unwrap();
        let out = child.wait_with_output().unwrap();
        if out.stdout != expected {
            failures.push(inp.file_name().unwrap().to_string_lossy().to_string());
        }
    }
    assert!(failures.is_empty(), "transcripts differ from the original: {:?}", failures);
    eprintln!("{} transcripts identical to the original", names.len());
}

fn play(args: &[&str], input: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_haunt"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    String::from_utf8_lossy(&child.wait_with_output().unwrap().stdout).to_string()
}

/// Production #17 splits "a b c then ..." into two commands.  In 1982 it
/// never fired, so the part after "then" was lost.
#[test]
fn fix_17_three_word_then() {
    let look = "We are at an intersection of two streets";
    let fixed = play(&["-s", "0"], "yes\noriginal\ndig with shovel then look\n");
    let orig = play(&["-s", "0", "--1982"], "yes\ndig with shovel then look\n");
    assert_eq!(fixed.matches(look).count(), 2, "fixed:\n{}", fixed);
    assert_eq!(orig.matches(look).count(), 1, "1982:\n{}", orig);
}

fn with_mode(path: &str, mode: &str) -> String {
    let text = std::fs::read_to_string(format!("{}/tests/easy/{}", env!("CARGO_MANIFEST_DIR"), path)).unwrap();
    let mut lines: Vec<&str> = text.lines().collect();
    lines[1] = mode; // the answer to "Original or easy mode?"
    lines.join("\n") + "\n"
}

/// 4.6.1 easy mode: a second death in the house costs 200 points and the
/// game goes on; in original mode the same play ends the game.
#[test]
fn easy_mode_second_death() {
    let easy = play(&["-s", "0"], &with_mode("house_second_death.in", "easy"));
    assert!(easy.contains("A cold voice rises from the floorboards:"), "{}", easy);
    assert!(easy.contains("Score = -220"), "{}", easy);
    let orig = play(&["-s", "0"], &with_mode("house_second_death.in", "original"));
    assert!(orig.contains("Your final score is"), "{}", orig);
    assert!(!orig.contains("rises from the floorboards"));
}

/// 4.6.1 easy mode: boarding the bus without tokens is an ordinary death.
#[test]
fn easy_mode_bus_without_tokens() {
    let easy = play(&["-s", "0"], &with_mode("bus_no_tokens.in", "easy"));
    assert!(easy.contains("starve to death"));
    assert!(easy.contains("Lazurus spell"), "{}", easy);
    assert!(easy.contains("Score = -20"));
    let orig = play(&["-s", "0"], &with_mode("bus_no_tokens.in", "original"));
    assert!(orig.contains("Your final score is"), "{}", orig);
}

/// haunt --map: the ground floor drawn from where the player has been, with
/// the objects the game has described; the game text is unchanged.
#[test]
fn map_draws_explored_rooms() {
    let input = "yes\noriginal\ngamma foyer\nw\ne\nn\n";
    let out = play(&["-s", "0", "--map"], input);
    assert!(out.contains("-- The house, ground floor --"), "{}", out);
    assert!(out.contains("*Closet       *-[Foyer        ]"), "{}", out);
    assert!(out.contains("[Closet       ]-*Foyer        *"), "{}", out);
    assert!(out.contains("Closet: wetsuit"), "{}", out);
    assert!(out.contains("Main hall: chair"), "{}", out);
    assert!(!out.contains("Library  "), "{}", out);
    let plain = play(&["-s", "0"], input);
    let mut w = out.lines();
    for line in plain.lines() {
        assert!(w.any(|l| l == line), "missing with the map on: {:?}", line);
    }
}
