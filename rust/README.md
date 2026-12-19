# HAUNT 4.6.1 in Rust

HAUNT is John E. Laird's adventure game, written in OPS4 at Carnegie-Mellon
from 1979 to 1982 and run under CMU MacLisp on DECsystem-10s. This program
runs the original game on a Rust port of Charles Forgy's OPS4 interpreter.

```
cargo run --release            # play
cargo test --release           # compare 97 transcripts with the 1982 original
```

Version 4.6.1 adds a choice at the start between original mode and easy
mode, fixes one bug in the 1982 rules, and names itself in the banner (see
*4.6.1* below). `--1982` runs the 1982 game exactly as it was.

Ready-built programs for Windows, macOS (universal: Intel and Apple Silicon)
and Linux (x86-64 and ARM64) are in `bin/`: `haunt`, the console game, and
`Haunt-map`, the game in a window with a map (see *Haunt-map* below).
`build-all.sh` rebuilds them from Linux, except the Mac `Haunt-map`, which
GitHub builds on a Mac (`.github/workflows/mac.yml`).

Options:

| option | effect |
|---|---|
| `-s N`, `--seconds N` | seed the random numbers as if started N seconds past the minute (the default is the current second, as the original did) |
| `--map` | draw a text map of the area you are in at every new place (see *Haunt-map*) |
| `--1982` | run the 1982 game exactly: no bug fix, no easy mode |
| `--trace` | report each production firing on stderr |
| `--ties` | warn on stderr when conflict resolution has to break a tie |
| `--rules` | list the compiled productions and their ratings |

## What runs

- **The productions are John's own source.** `lisp/hauntp.mps`, `haunth.mps`,
  `haunto.mps` and `hauntb.mps` hold 1,520 productions, embedded unchanged,
  loaded in the order `HAUNT.LOAD` gives. They come from
  github.com/PDP-10/its, `src/haunt`.
- **The phrase tables** for `<SENTENCE>` come from `lisp/tlist.lsp`, in the
  same directory.
- **The engine** is a port of `OPS4.MCL` (Forgy, 1979) and of HAUNT's Lisp
  support code (`USER.LSP`, `HAUNT.LSP`). It covers:
  - the LHS compiler's parse, including its quirks
  - match, conflict resolution and act
  - the `<READ>` tokenizer
  - Haunt's RHS functions: `<SENTENCE>`, `<CAPTOSM>`, `<TIME-INCR>`, `<RAN>`, `<WRONG>` and `<EXIT>`
- **Start-up** repeats `(BEGIN)`:
  1. `(START 'START)` builds the world.
  2. The random generator is advanced once per second of the current minute.
  3. `(CONTINUE 'XYZZY)` starts the game.
- **Random numbers** use MacLisp's own `RANDOM`. That's the additive generator
  from `ARITH.93`, started from the 71-word state saved in the 1982 core
  image. So the insults, the `<RAN>` events and everything else random come
  out as the original's did for the same start second.

## Is this the 1982 game?

Yes. It was checked three ways.

1. **The source matches the binary.** `HAUNT.EXE` 4.6 (21 June 1982) is a
   MacLisp core image that holds the compiled Rete network. It didn't keep the
   LHS source (`KEEP-LHS OFF`). `recovery/` decodes the MacLisp heap and
   decompiles the network back into productions. Comparing that with the
   source:
   - All 1,520 RHSs are identical, and in the same order.
   - All LHSs agree, except the 12 wine-rack rules (#560–#573). Their
     nested-list tests are beyond the decompiler; that's a limit of the
     decompiler, not a difference in the game.
2. **The run statistics agree.** The hidden `xstat` command halts the game and
   prints OPS4's statistics. Firings, RHS actions, mean and maximum
   working-memory size, and mean and maximum conflict-set size all agree with
   the original. So the recognize-act cycle runs the same way.
3. **Transcripts are byte-identical.** The original image was run on a PDP-10
   emulator, with its clock set to 22:00:00, for 1,009 scripted sessions. The
   scripts include walkthroughs and a perfect-score game, and they come from
   John Scalo's and DGR Labs' Haunt ports (MIT licence). This port, run with
   `-s 0`:
   - reproduces 1,003 of them byte for byte;
   - in the remaining 6, differs only in the statistics lines that `xstat`
     prints (see below).

   `tests/golden` keeps 97 of these sessions as a regression test.

## Design: one OPS4 engine plus the original rules

The rules could have been merged into Rust code. Instead, OPS4 is a separate
engine, and the original source is embedded as data.

- **The rules stay yours.** The `.mps` files are the program, unedited. They're
  readable and editable, and they can be checked against the 1982 binary.
- **The behaviour lives in a small engine.** OPS4's conflict resolution (data
  recency, then number of CEs, then constants, then age of the production) and
  its act phase both shape what the player sees:
  - the act phase adds new elements right to left;
  - a production can't add and delete the same element, and the leftmost of
    the two actions wins.

  Putting these in one place is the only practical way to get them right
  everywhere.
- **Compiling the rules into Rust gains nothing.** The game has 1,520 rules and
  about 60 working-memory elements, and a full perfect-score game takes 0.06
  seconds. Generated Rust would bury the production system, which is the point
  of Haunt.

The engine doesn't build a Rete network. Instead it:
- re-matches only the productions that could be affected by each
  working-memory change;
- keeps the conflict set exactly as Forgy's network maintains it:
  - an instantiation enters when a change creates it, or when a `<REASSERT>`
    renews one of its elements;
  - it leaves when it fires, or when it stops matching;
  - newer entries sit at the front of the list.

Time tags follow `FIND-EQUAL-WME`. Every lookup counts as an action, including
the lookups that `<DELETE>` does, and adding an element that already exists
gives it a fresh time tag.

There is one place where the Rete's internal ordering could matter. That's when
two instantiations of the same production have identical time tags. In all
1,009 sessions it happened once: production #1209, with two `NAME` elements
bound either way round. Both orders lead to the same deletions and the same
output.

## 4.6.1

The 1982 files in `lisp/` are left as John wrote them. The 4.6.1 changes come
in two forms, both skipped by `--1982`:

- **New rules** are in `lisp/haunt461.mps`, loaded after the four 1982 files.
- **Edits to the 1982 text** are applied when the source is loaded (`FIXES` in
  `src/main.rs`).

### Original or easy mode

After "Have you played before?" (and the welcome text, for a novice), the game
asks:

```
 Original mode is the game as it was in 1982: die twice and it is over.
 In easy mode a death costs you 200 points, but you play on.
 Original or easy mode?[original]
```

**Original mode** is the 1982 game. In each region, the first death is undone
for 20 points:

| region | death marker | who revives you |
|---|---|---|
| house | `DIE` | the Cleric |
| outside | `ODIE` | the Bus driver |
| ocean | `BDIE` | Neptune |

The second death ends the game.

**Easy mode** puts the atom `EASY` in working memory, which changes two things:

- **Every death after the first costs 200 points, and the game goes on.** The
  new rule for each region:
  1. removes `DIED` and takes 180 points;
  2. has the region's ghost voice say it is tempted to make you haunt the place
     forever, but lets you play on.

  The 1982 revival then runs as for a first death: its message, its 20 points,
  and, in the house, dropping what you hold in the closet.
- **Three deaths that ended the game at once in 1982 become ordinary deaths:**
  - cancer from the cigarette (house)
  - the speargun fired on land (house)
  - boarding the bus with no tokens (outside)

  The 1982 speargun rule also deleted the player's location, which the revival needs,
  so the easy-mode version keeps it. Turning into a baby after drinking the
  fountain-of-youth water still ends the game: it isn't a death.

No 1982 rule was changed for any of this. Each new rule matches everything the
rule it overrides matches, plus `EASY` or one more copy of the death marker, so
OPS4's conflict resolution picks it alone.

**Tests:**
- In original mode, all 1,009 recorded sessions play as in 1982 (apart from the
  #17 fix).
- In easy mode, all three regions revive repeatedly.
- `tests/golden.rs` checks both modes.

### Bug fix

- **Production #17** splits a three-word command followed by "then" (for
  example `dig with shovel then look`).
  - *The bug:* in the source, `& =Q` came after the `<NOT>`. OPS4 compiled `&`
    as a condition matching the atom `&`, and `=Q` as a condition matching any
    element. No `&` element ever exists, so the rule never fired, and
    everything after "then" was silently dropped.
  - *The fix:* the binding now sits on the second INPUT element.
  - *Effect:* 24 of the 1,009 recorded sessions change, and #17 fires in each
    of them.
  - *Test:* `tests/golden.rs` checks the 1982 and fixed behaviour.

### Banner

- **Start-up banner** now reads `This is HAUNT. Version 4.6.1 [12/2026 - Ops4 (Rust)]`.
  The NEWS text (`Version 4.6, 6-21-82`) is unchanged.

## Known differences

- **`xstat` statistics.** OPS4 printed the Rete's token-memory size and the
  KL10's CPU time. Neither has a counterpart here: the token-memory line is
  omitted, and the time is this machine's. The means are printed to about 9
  digits, and PDP-10 single precision sometimes differed in the last digit.
- **Line breaking.** MacLisp line breaking is off, because the original never
  breaks long lines either.
- **Control characters.** These are not printed. There's a literal ^Y in the
  ALICE COOPER message; the original shows nothing for it.

## Files

| path | contents |
|---|---|
| `src/compile.rs` | LHS compiler (CMP-PRIN-FORM, CMP-CONDITION, CMP-LIST) and ratings |
| `src/engine.rs` | working memory, matcher, conflict set, MAIN cycle, RHS interpreter, `<READ>`, Haunt's Lisp functions |
| `src/rng.rs`, `src/rng_state.rs` | MacLisp RANDOM and its saved state |
| `src/reader.rs`, `src/printer.rs`, `src/value.rs` | MacLisp reader, PRINC/PRIN1, data |
| `lisp/` | the original Haunt source files |
| `recovery/` | the core-image decoder and Rete decompiler (Python), the decompiled production memory, and the initial working memory saved in the image |
| `src/lib.rs`, `src/main.rs` | the game as a library, and the console program |
| `src/automap.rs`, `maps/`, `tools/` | the map: run-time code, the offline table, and the script that makes it |
| `src/hint.rs`, `src/solution.rs` | gammax hints |
| `src/bin/haunt_map.rs`, `assets/`, `paint/mapback/` | the Haunt-map window, its fonts and pictures, and the composition of the house painting |
| `tests/` | transcript comparisons with the original |
| `bin/`, `build-all.sh` | ready-built programs and the script that makes them |

## Sources

- **Haunt source:** github.com/PDP-10/its, `src/haunt`. Copyright 1979–1982 John E. Laird.
- **OPS4:** C. L. Forgy, *OPS4 User's Manual*, CMU-CS-79-132 (1979), and
  `OPS4.MCL` in the same ITS directory. Copyright 1979 Charles L. Forgy.
- **MacLisp `RANDOM`:** `src/l/arith.93`, in the ITS repository.
- **HAUNT.EXE and the PDP-10 emulator** used as the reference: the
  gschmidl/interactive-fiction repository on GitHub, under
  `PDP-10 games/Haunt (PDP-10, TOPS-10, OPS4)`.

## Haunt-map

`Haunt-map` is a second version, separate from the console game: the same
game in a window, with a map above the text that draws itself as you
explore. The game clock and score are at the top right and your commands are
in red. Typing **gammax** turns on hints: a box at the bottom right says what
to do next, from a verified solution (`src/hint.rs`, `src/solution.rs`). At
midnight a ghost moose charges through the map.

* **Areas.** Every place belongs to one of 18 submaps: outside the wall, the
  grounds inside the wall (with the house and the garage), the three floors
  of the house, the cellar, the wine racks, three levels of air ducts, the
  hot springs, the bathysphere, and the ocean at the surface and at each of
  its five depths.  Only the area you are in is drawn, with its name at the
  bottom left.
* **What you have explored.** A room appears once you have been in it; a
  path joins two neighbouring rooms once you have walked between them.  The
  room you are in glows.  A room you left by going up is marked ↑, down ↓,
  both ↕, and by any other way out of the area (a door to the grounds, a duct
  that twists to another level) +.  Teleports, deaths and revivals move you
  without drawing a path.
* **Ways out.** Arrows point out of your room in each direction you could
  go right now, and triangles marked *up* and *down* show the ways up and down.
  They are found by trying each move (n, s, e, w, u, d) on a copy of the game
  before you type (`Engine::open_directions`), so closed doors, walls and the
  house itself count; a move that would kill you is not shown.
* **Background.** Behind the map is an original painting of the house
  (`assets/img/MapBack.webp`, composed by `paint/mapback/compose.py` and
  painted in watercolour), dimmed so the map
  reads.  Every two minutes a ghost drifts into an upper window of the right
  wing, lingers, now and then blinks, and drifts away.
* **The midnight bell.** At midnight a deep bell tolls twelve times (a church
  bell's partials over a 98 Hz fundamental, synthesised in memory; on Windows it
  is played with the system sound API, on a Mac with `afplay`, and on Linux
  with `pw-play`, `paplay` or `aplay`, whichever is installed), and the ghost moose charges on the twelfth
  stroke.
* **Objects.** Each room shows the objects the game has described there, as
  long as they were still there when you last looked.  An object counts as
  described when the game has printed its name, or the line the 1982 rules
  print when it lies in your room (*There is a work of ugly modern art on the
  ground.* shows the painting).  On the lawn, wine racks, ducts and ocean,
  which are grids of small squares, a square with objects shows a letter, and
  the letters are listed at the top left.

How it is made:

* **Offline.** `tools/automap.py` reads the 1982 rules and writes
  `maps/automap.tsv`, giving every place (575 of them) an area and a cell.
  The named rooms are placed by hand in the script; the lawn, wine racks,
  ocean, beach and ducts are generated (the ducts from the moves in the
  rules).  The script checks the 184 moves it finds between named places in
  the rules, and fails if an n/s/e/w move between two places of one area
  doesn't go to the next cell in that direction.  It also collects, for each
  object, the lines the rules print when it is lying where you are.
* **At run time.** `src/automap.rs` is called each time the game is about to
  read a command.  It reads working memory (the newest `PLACE`, the newest
  `WENT`, the `IN` elements) and what was printed since the last command, and
  gives the window the explored part of the current area through
  `Engine::map_hook`.  It never changes working memory, so the game plays
  the same with the map as without it.
* The console game can draw the same map as text with `haunt --map`; without
  the option it is unchanged.  `tests/golden.rs` checks that `--map` draws the
  rooms visited and their objects and leaves the game text as it was.

Build:

    cargo build --release --features map --bin Haunt-map

On Linux the window needs the usual desktop libraries (X11 or Wayland,
OpenGL and libxkbcommon), which any desktop already has. The Mac build has
to be linked on a Mac, so `.github/workflows/mac.yml` builds it on GitHub's
Mac machines and commits it to `bin/macos/`.
