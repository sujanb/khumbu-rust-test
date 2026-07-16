# Port Apache Commons CSV (Java) to Rust

## Goal

Port the `org.apache.commons.csv` library from Java to a single Rust crate. The Java reference
source is checked in read-only under `java/` (the `org/apache/commons/csv/*.java` tree). The Rust
crate skeleton is under `rust/` — an empty cargo lib crate named `commons_csv`. The finished port
is a behaviorally faithful Rust implementation of the library's public surface, verified against the
Java reference's documented behavior with `cargo test`.

This is a **port / conversion** spec (Java → Rust). Treat the Java under `java/` as the source of
truth for behavior; do not invent behavior the reference does not have, and do not silently drop
behavior it does.

## Layout — module-per-type (LOAD-BEARING)

- Workers write **ONLY** `rust/src/<module>.rs` — exactly one Rust module per Java type.
- Workers **NEVER** edit `rust/src/lib.rs` or `rust/Cargo.toml`. The runner OWNS `lib.rs` and
  regenerates it mechanically at land time (one `pub mod <module>;` per landed module) from the set
  of landed modules — a worker that touches `lib.rs` will have that edit dropped, and parallel edits
  to it would collide. If a task needs a new crate dependency, call it out in the task's
  `objective`/acceptance so it can be added through a licensed `scaffold`/`integration` task, not by
  editing `Cargo.toml` on a worker branch.
- Module file names are snake_case of the Java type, e.g. `QuoteMode.java` → `rust/src/quote_mode.rs`,
  `CSVFormat.java` → `rust/src/csv_format.rs`, `ExtendedBufferedReader.java` →
  `rust/src/extended_buffered_reader.rs`.

## Decomposition — one task per type, wired with `depends_on`

Create one `kind:"implementation"` task per Java type and set `depends_on` so foundation types land
before their consumers. Dispatch in dependency waves (a task's worker only starts once its
dependencies have landed on integration). Suggested tasks, foundation-first:

1. **Foundation (no deps)** — dispatch these in Wave 1, in parallel:
   - `constants` — `Constants.java` → `rust/src/constants.rs` (character/string constants).
   - `quote_mode` — `QuoteMode.java` (enum) → `rust/src/quote_mode.rs`.
   - `duplicate_header_mode` — `DuplicateHeaderMode.java` (enum) → `rust/src/duplicate_header_mode.rs`.
   - `csv_exception` — `CSVException.java` → `rust/src/csv_exception.rs` (the crate's error type).
   - `token` — `Token.java` → `rust/src/token.rs` (the lexer token + its `Type` enum).
2. **Readers / formatting model** (depend on foundation):
   - `extended_buffered_reader` — `ExtendedBufferedReader.java` → `rust/src/extended_buffered_reader.rs`
     (depends_on: `constants`).
   - `csv_format` — `CSVFormat.java` → `rust/src/csv_format.rs` (the builder + format config; the
     largest type — depends_on: `quote_mode`, `duplicate_header_mode`, `constants`).
3. **Lexing** (depends on the above):
   - `lexer` — `Lexer.java` → `rust/src/lexer.rs`
     (depends_on: `token`, `extended_buffered_reader`, `csv_format`, `constants`).
4. **Records + I/O** (top of the graph):
   - `csv_record` — `CSVRecord.java` → `rust/src/csv_record.rs` (depends_on: `csv_format`).
   - `csv_parser` — `CSVParser.java` → `rust/src/csv_parser.rs`
     (depends_on: `lexer`, `csv_format`, `csv_record`, `token`).
   - `csv_printer` — `CSVPrinter.java` → `rust/src/csv_printer.rs`
     (depends_on: `csv_format`, `quote_mode`, `constants`).

Adjust the exact edges to match what you find while reading `java/`, but keep the invariant:
enums/`Token` first, then `Lexer`/`CSVFormat`, then `CSVRecord`/`CSVParser`/`CSVPrinter`. Coalesce
into one task only if two types are genuinely mutually recursive.

## Scope surface (enumerate from `java/`)

Enumerate the reference's public surface from `java/` and mark each item IN or OUT (no third
bucket), persisting it to `.parallel-agents/scope_surface.json` and the spec's `## Scope surface`
table. At minimum cover, IN:

- `CSVParser` reading: records, headers (named-column access), skipping the header record, comment
  markers, ignoring empty/surrounding whitespace, trimming.
- `CSVPrinter` writing: printing records, quoting per `QuoteMode` (ALL / MINIMAL / NON_NUMERIC /
  NONE), escaping, delimiter/record separator handling.
- `Lexer` tokenization: delimiters, quotes, escapes, embedded newlines inside quotes, EOF/EOL tokens
  (drive `Token.Type`).
- `CSVFormat` config + the predefined formats (DEFAULT, EXCEL, RFC4180, TDF, etc.) as exposed by the
  reference — treat each predefined format as an input axis.
- Duplicate-header handling per `DuplicateHeaderMode`.

Anything you deliberately defer goes to OUT **with a reason** (e.g. deprecated APIs, JDBC/`ResultSet`
integration, `java.io`-specific constructors that have no Rust analogue) — declare it, don't leave it
silent.

## Testing / oracle — `cargo test` is the gate

- Judges verify a task's branch (and the post-merge integration branch) by running
  `cargo test --manifest-path rust/Cargo.toml`. It MUST build and pass with REAL assertions.
- Every module lands with unit tests that assert behavior against the Java reference (same input →
  same tokens/records/output), not stubs. A module that compiles but has empty/trivial tests does
  NOT satisfy its acceptance criteria and must be rejected at review/judge.
- Author golden fixtures for the cross-cutting axes (round-trip parse→print, each predefined
  `CSVFormat`, each `QuoteMode`, quoted-field edge cases) via `kind:"golden"` tasks and wire the
  implementation tasks' `golden_fixtures` to them.
- Lower the correctness criteria into `.parallel-agents/acceptance.json` — this is a port spec, so an
  empty acceptance table is refused at `spec_complete`.

### Golden runner — file locations (LOAD-BEARING for the test-author)

A `kind:"golden"` test-author's golden runner (`.parallel-agents/tests/golden.json`'s `command`) is
run by the gate with **cwd = the workspace root** (the tree containing `java/` and `rust/`), and is
**pinned at authoring** — editing it afterward fails the completion gate closed (anti-forgery). So
author it ONCE, correctly:

- The **candidate Rust** is at `rust/` **relative to cwd** (`rust/src/<module>.rs`,
  `rust/Cargo.toml`). Prefer `cargo test --manifest-path rust/Cargo.toml`, or locate sources with
  `find rust -name '<module>.rs'` from cwd. Do NOT look for the candidate under `$PA_REFERENCE_DIR`.
- The **Java reference** is at `$PA_REFERENCE_DIR` (the `java/` tree) — read it there for reference
  behavior. Expected-value fixtures are at `$PA_GOLDEN_FIXTURES_DIR`; write the verdict to
  `$PA_GOLDEN_RESULT`.

If the runner can't find the candidate, that is a runner bug to fix BEFORE authoring completes —
never patch `golden.json` after the fact.

## Done

`spec_complete` is declared only when ALL of:

1. Every planned module (`constants`, `quote_mode`, `duplicate_header_mode`, `csv_exception`,
   `token`, `extended_buffered_reader`, `csv_format`, `lexer`, `csv_record`, `csv_parser`,
   `csv_printer`, plus any you add) has LANDED on integration.
2. `cargo test --manifest-path rust/Cargo.toml` is GREEN on the integration branch (build clean,
   all tests pass, no ignored/stubbed core tests).
3. The scope surface is fully accounted for — every enumerated axis is covered-green or
   explicitly-OUT-with-a-reason, and the acceptance table is non-empty and satisfied.
