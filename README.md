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
| `rust/bin/` | ready-built programs for Windows, macOS and Linux |

## Playing

There are two programs, each for Windows, Mac and Linux:

- **haunt** is the game as it was, played in a terminal window.
- **Haunt-map** is the same game in its own window, with a map above the
  text that draws itself as you explore, the game clock and score, hints
  (type `gammax`), and a ghost moose and a tolling bell at midnight.

| computer | programs |
|---|---|
| Windows | `rust/bin/windows/haunt.exe`, `rust/bin/windows/Haunt-map.exe` |
| Mac (Intel or Apple Silicon) | `rust/bin/macos/haunt`, `rust/bin/macos/Haunt-map` |
| Linux, x86-64 | `rust/bin/linux-x86_64/haunt`, `rust/bin/linux-x86_64/Haunt-map` |
| Linux, ARM64 (e.g. Raspberry Pi 4/5) | `rust/bin/linux-arm64/haunt`, `rust/bin/linux-arm64/Haunt-map` |

- **Windows:** run `haunt.exe` from a Command Prompt or PowerShell window;
  double-click `Haunt-map.exe`.
- **Mac and Linux:** a downloaded file loses its "executable" mark, so restore
  it in Terminal first:

  ```
  chmod +x haunt Haunt-map
  ./haunt         # or ./Haunt-map
  ```

- **Mac security warning:** the Mac program is not notarized by Apple, so the
  first run is blocked with a message about an unverified developer. Either:
  - choose *Open Anyway* in System Settings, under Privacy & Security; or
  - run `xattr -d com.apple.quarantine haunt Haunt-map` once in Terminal.

To build it yourself, install Rust, then run `cargo run --release` in `rust/`
(`cargo run --release --features map --bin Haunt-map` for the map version).
`rust/build-all.sh` makes all the programs in `rust/bin/` from Linux.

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
