# HAUNT

HAUNT is a text adventure by John E. Laird, written in OPS4 at Carnegie-Mellon
from 1979 to 1982. It ran under MacLisp on DECsystem-10s, and was one of the
largest production systems of its day, with 1,520 productions. You start at a
bus stop and look for treasure in a haunted mansion.

## Contents

| path | contents |
|---|---|
| `tape/haunt.tap.gz` | TOPS-10 tape image (added 2017) |
| `files/haunt.exe` | the PDP-10 executable extracted from the tape (added 2017) |
| `rust/` | HAUNT 4.6.1: the original OPS4 rules running on a Rust port of Charles Forgy's OPS4 interpreter (2026) |
| `rust/bin/windows/haunt.exe` | a ready-built Windows program |

## Playing

- **On Windows:** run `rust/bin/windows/haunt.exe` in a console window.
- **Elsewhere:** build from `rust/` with Rust installed:

  ```
  cd rust
  cargo run --release
  ```

At the start the game asks which mode to play:
- **Original mode** is the 1982 game: you die twice and it is over.
- **Easy mode:** every death after the first costs 200 points, and you play on.

`--1982` runs the 1982 game exactly as it was.

## How the Rust version was made

- **The rules.** The productions are the original 1982 source files (from the
  `src/haunt` directory of github.com/PDP-10/its), embedded unchanged.
- **Checked against the binary.** They were checked against the 1982
  executable by decompiling the Rete network in its MacLisp core image (see
  `rust/recovery/`):
  - every right-hand side is identical;
  - every left-hand side agrees, except 12 rules with nested lists that the
    decompiler can't decode.
- **Checked against play.** The original executable, run on a PDP-10 emulator,
  and the Rust version produce byte-identical output for 1,003 of 1,009
  recorded play sessions. The other six differ only in a hidden statistics
  command that reports timings of the 1982 machine.

The details are in `rust/README.md`.

## Credits

- **HAUNT:** Copyright (C) 1979, 1980, 1981, 1982 John E. Laird.
- **OPS4:** Charles L. Forgy, *OPS4 User's Manual*, CMU-CS-79-132 (1979).
- **The 2026 Rust port and the 4.6.1 changes:** written by Claude, supervised by John E. Laird.
