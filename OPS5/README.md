# HAUNT in OPS5

HAUNT 4.6 (John E. Laird, 1979–82) has 1,520 OPS4 productions. Here they are
translated to OPS5 and run on Forgy's public-domain Common Lisp OPS5.

```
sbcl --script run-haunt.lisp            # play (seeded from the clock, as in 1982)
sbcl --script run-haunt.lisp 0          # seeded as the recorded 1982 sessions were
sbcl --script run-haunt.lisp 0 --trace  # OPS5's watch 1: each firing and its time tags
```

You need SBCL (any Common Lisp should do) and the OPS5 interpreter in `ops5/`.
That's github.com/sharplispers/ops5, a copy of the CMU AI Repository's OPS5
(public domain); a copy is included.

## Files

| file | what it is |
|---|---|
| `haunt.ops` | the 1,520 productions in OPS5, each under its OPS4 original as a comment |
| `haunt-support.lisp` | the RHS functions HAUNT's Lisp code provided: `haunt-read`, `captosm`, `time-incr`, `sentence`, `wrong`, `ran`, `haunt-exit` |
| `haunt-tables.lisp` | the phrase tables (TLIST.LSP) and the MacLisp `RANDOM` state from the 1982 core image |
| `ops4-compat.lisp` | two OPS4 behaviours, each behind a switch (see below) |
| `haunt-ratings.lisp` | OPS4's conflict-resolution rating for each production |
| `run-haunt.lisp` | loads it all and plays: (START), then (XYZZY), as (BEGIN) did |
| `translator/` | the translator (Python), so the translation can be redone or changed |
| `test/compare.py` | replays the 97 recorded 1982 sessions and compares the output |

## The mapping

An OPS4 element is a list, `(PLACE LAWN ISIDE 3 7)`. In OPS5 its first atom is
the class and the rest are attributes `a1`, `a2`, ..., which `literal` pins to
fields 2, 3, ...:

```
(place ^a1 lawn ^a2 iside ^a3 3 ^a4 7)
```

So the OPS5 element is the same flat list as the OPS4 one. An atom element
such as `READ` becomes `(read)`, a class with no attributes.

- **Exact lengths.** OPS4's `(INPUT GET LAMP)` matches only a three-item
  list. An OPS5 condition only tests the attributes it names. So the next
  field must be `nil` (`^a3 nil`), and the last one named must not be
  (`{ <x> <> nil }`). These tests are left out where the class can't be
  longer or shorter.
- **Segment variables** (`! =X`, in 703 condition elements). Where `=X` is only
  copied on the RHS, it becomes `(substr <e> k inf)`, which copies the
  fields from k on. Where it's compared with another element, the fields
  are bound one by one up to the class's longest length (`<x-1> <x-2> ...`,
  where nil matches nil).
- **`! #X`** (the rest must differ). When the two elements are of different
  classes, as in "the rope is not here", this becomes a negated condition:
  no such element has `=X` as its rest. When they're of one class (two
  different LIKES answers), it becomes one production per field that can
  differ.
- **`& =A`** becomes an element variable, `{ <a> (...) }`.
- **`<ANY>`, `<GT>`, `<LT>`, `#X`, `<X`, `>X`** become `<< >>`, `>`, `<`,
  `<>`, `<=`, `>=`.
- **A `#X` before `=X` binds X.** OPS4 allowed this. OPS5 needs the binding
  first, so the earlier field gets a fresh variable, and the binding
  occurrence tests against it.
- **The act phase.** OPS4 did all of a production's deletes after its RHS ran,
  then its adds right to left (so the leftmost add is the newest). It also
  ignored an add or a delete of an element the other was already doing,
  whichever came first. The OPS5 RHS is ordered so the time tags come out
  the same: writes, then removes, then makes in reverse. Nine productions
  sometimes add exactly the element they delete (#8 when you type
  `turn on on`, #619 when the casket is already closed). Each is split in
  two: one for when the elements are the same, one for when they aren't.
- **`<REASSERT>`** becomes a `modify` that changes nothing. That gives the
  element a new time tag and lets its instantiations fire again, as
  REASSERT did.
- **Nested lists.** There's only one: the wine racks keep your position as
  `(PLACE WINE RACKS (E E E) (N N))`, a count in unary. In OPS5 the two
  counts are integers, `(place ^a1 wine ^a2 racks ^a3 3 ^a4 2)`, translated
  by hand (#560–573, #654). A sublist could also be a separate element with
  an id. But other rules compare whole places (`(PLACE ! =X) (IN obj ! =X)`),
  and integers keep those comparisons working unchanged.
- **#110 (LOOK)** deletes `(WASAT ! =Y)` by value, without matching it. OPS5
  can only remove what it matched, so this is two productions, with and
  without that element.
- **Five productions could never fire, even in OPS4.** They're kept as
  comments, with the reason: #17, #120, #731, #1136, #1437. For example, #17
  has `& =Q` after a `<NOT>`, which 4.6.1 fixes. Two more never fire because
  they need an element nothing makes: #565 (`WAST`, a typo for `WASAT`) and
  #1007 (`= A` for `=A`). They are translated anyway.

This is the 1982 rule set, as `haunt --1982` runs it. The 4.6.1 additions
(easy mode, the #17 fix, the banner) aren't included.

## Where OPS4 and OPS5 differ: `ops4-compat.lisp`

Two differences aren't in the rules but in the interpreters. They decide what
the game does.

1. **Working memory is a set in OPS4.** Adding an element that is already
   there makes no copy; it gives the element a new time tag, and its
   instantiations rank by that tag. OPS5 adds a second copy, which matches
   again. HAUNT depends on this every turn:
   - `READ` is re-added each turn;
   - `(WENT N)` is re-added on every move north, so FORWARD finds the latest
     direction by recency;
   - `BUS-STOPPED` is re-added each time you wait.

   With `*ops4-working-memory*` on, a make of an element already present
   gives it a new time tag instead.
2. **Ties in conflict resolution.** Both systems rank by recency first. On a
   tie, OPS5's LEX takes the production with more tests. OPS4 took more
   condition elements, then more constants, then the later production in the
   source. With `*ops4-conflict-resolution*` on, the productions get OPS4's
   ratings.

Both switches are on by default. `--ops5` turns both off (plain OPS5).
`--multiset` turns off only the first, and `--lex` turns off only the second.

There's also one fix to this Common Lisp OPS5 itself, in
`haunt-support.lisp`. Its `write` passed the text to FORMAT as a control
string, so the line of `~` printed when you go crazy came out wrong.

## Is it the same game?

`test/compare.py` replays the 97 recorded sessions in `haunt-rs/tests/golden`.
They were recorded on the 1982 executable under a PDP-10 emulator. The test
compares the output line by line, ignoring blanks at the ends of lines
(OPS4's write puts a blank before each value, OPS5's after).

| configuration | sessions identical |
|---|---|
| OPS5 + both OPS4 switches (default) | 97 of 97 |
| set working memory, OPS5's LEX ratings (`--lex`) | 3 of 97 |
| OPS4 ratings, OPS5's multiset working memory (`--multiset`) | 8 of 97 (1 loops) |
| plain OPS5 (`--ops5`) | 0 of 97 (2 loop) |

So HAUNT depends heavily on both. Ties are everywhere: when you arrive
somewhere, a dozen productions match only the new PLACE element, and OPS4
prints their descriptions in source order. Specificity is also a poor guide
in this translation, because the length tests (`^a3 nil`) count as tests.

To redo the translation (for example after changing `translator/manual.py`):

```
python3 translator/translate.py HAUNT-RS/lisp haunt.ops    # also writes haunt-ratings.lisp
python3 translator/gen_tables.py HAUNT-RS/lisp/tlist.lsp HAUNT-RS/src/rng_state.rs haunt-tables.lisp
HAUNT_GOLDEN=HAUNT-RS/tests/golden python3 test/compare.py [--ops5|--multiset|--lex]
```

## Limits

- Input is compared field by field up to 12 words. Longer input still works,
  but two inputs that differ only after word 12 compare as equal.
- Parentheses typed in a command separate words. In OPS4 they made a sublist,
  which no rule expects.
- `xstat` halts with OPS5's statistics, not OPS4's.
