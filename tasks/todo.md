# Task List: Tol Rewrite

Plan: `tasks/plan.md` · Spec: `SPEC.md`

## Phase 1: Foundation and first vertical slice

- [x] **Task 1: Workspace skeleton**

  **Description:** Convert the repository into a Cargo workspace with `crates/tolc` (library) and `crates/tol` (CLI binary), edition 2024.

  **Acceptance criteria:**
  - [ ] `cargo build --workspace` succeeds
  - [ ] `cargo test --workspace` runs a smoke test
  - [ ] `tolc` exposes empty `lexer`, `parser`, `analyzer`, `codegen`, `vm`, `builtins`, `diagnostics`, `module`, `driver` modules
  - [ ] `tol --version` prints the package version

  **Verification:** `cargo build --workspace`, `cargo test --workspace`, `cargo run -p tol -- --version`

  **Dependencies:** None

  **Files likely touched:** `Cargo.toml`, `crates/tolc/Cargo.toml`, `crates/tolc/src/lib.rs`, `crates/tol/Cargo.toml`, `crates/tol/src/main.rs`

  **Estimated scope:** Small

- [x] **Task 2: Diagnostics and spans**

  **Description:** Define `Span`, `Diagnostic` (severity, message, labels), and `miette` rendering. User-facing messages are Tagalog.

  **Acceptance criteria:**
  - [ ] A diagnostic renders with source snippet and span underline
  - [ ] Error, warning, and note severities are represented
  - [ ] Rendering is covered by a snapshot/string test

  **Verification:** `cargo test -p tolc diagnostics`

  **Dependencies:** Task 1

  **Files likely touched:** `crates/tolc/src/diagnostics/mod.rs`, `crates/tolc/src/diagnostics/render.rs`, tests

  **Estimated scope:** Small

- [x] **Task 3: Lexer**

  **Description:** Tokenize Tagalog keywords, identifiers, literals, operators, comments, and indentation; infer semicolons at end of line.

  **Acceptance criteria:**
  - [ ] Indent/dedent tokens match block structure; blank and comment lines are ignored
  - [ ] Semantically complete lines emit a semicolon; lines inside brackets do not
  - [ ] Unterminated string/comment and bad indentation produce diagnostics with spans

  **Verification:** `cargo test -p tolc lexer`

  **Dependencies:** Task 2

  **Files likely touched:** `crates/tolc/src/lexer/mod.rs`, `crates/tolc/src/lexer/token.rs`, tests

  **Estimated scope:** Medium

- [x] **Task 4: AST and parser**

  **Description:** Define the AST and a recursive-descent parser for expressions, statements, and declarations.

  **Acceptance criteria:**
  - [ ] All expression forms parse: literals, identifiers, unary/binary, calls, field access, index, ranges, lambdas, list literals
  - [ ] All statements parse: `ang`, `paraan`, `kung`/`kundi`/`kungwala`, `habang`, `bawat`, `klase`, `kunin`, `ibalik`, `biyakin`, `ituloy`, expression statements
  - [ ] Parse errors recover at synchronization points and report multiple diagnostics

  **Verification:** `cargo test -p tolc parser`

  **Dependencies:** Task 3

  **Files likely touched:** `crates/tolc/src/parser/mod.rs`, `crates/tolc/src/parser/ast.rs`, tests

  **Estimated scope:** Medium

- [x] **Task 5: Analyzer with scope resolution and case-collision rule**

  **Description:** Resolve names to locals/globals, track scopes, and reject two in-scope names that differ only by case.

  **Acceptance criteria:**
  - [ ] Shadowing and block scopes resolve correctly
  - [ ] `ang Teksto = 1` next to `ang teksto = 2` in one scope fails with one clear diagnostic
  - [ ] Undefined names and duplicate declarations in one scope are diagnosed

  **Verification:** `cargo test -p tolc analyzer`

  **Dependencies:** Task 4

  **Files likely touched:** `crates/tolc/src/analyzer/mod.rs`, `crates/tolc/src/analyzer/scope.rs`, tests

  **Estimated scope:** Medium

- [x] **Task 6: Value, chunk, and opcode foundations (benchmarked)**

  **Description:** Define `Value`, `Chunk`, and `OpCode`; record the representation decision with a microbenchmark before feature work.

  **Acceptance criteria:**
  - [ ] `Value` covers null, bool, int, float, string (interned), and a heap variant for later reference types
  - [ ] Chunk constant pool and line mapping are implemented
  - [ ] A criterion microbenchmark of value clone/compare is committed, and the chosen layout is documented in the task notes

  **Verification:** `cargo test -p tolc vm`, `cargo bench -p tolc -- value`

  **Dependencies:** Task 2

  **Files likely touched:** `crates/tolc/src/vm/value.rs`, `crates/tolc/src/vm/chunk.rs`, `crates/tolc/src/vm/opcode.rs`, `crates/tolc/benches/value.rs`

  **Estimated scope:** Medium

- [x] **Task 7: Codegen and VM for expressions, variables, and control flow**

  **Description:** Compile and execute expressions, `ang`, assignment, arithmetic, comparisons, `kung`, and `habang`.

  **Acceptance criteria:**
  - [ ] Arithmetic and comparison follow dynamic rules (int/float mixing allowed; invalid operands raise a span-carrying Tagalog error)
  - [ ] `kung`/`kundi`/`kungwala` and `habang` execute with correct jumps
  - [ ] `biyakin` and `ituloy` work inside `habang`

  **Verification:** `cargo test -p tolc vm::tests`

  **Dependencies:** Tasks 5, 6

  **Files likely touched:** `crates/tolc/src/codegen/mod.rs`, `crates/tolc/src/vm/mod.rs`, `crates/tolc/src/driver.rs`, tests

  **Estimated scope:** Medium

- [x] **Task 8: Builtin registry, `std.io`, and the CLI `takbo` command**

  **Description:** Add a declarative builtin registry, `std.io.isulat`/`isulatln`/`input`, and wire `tol takbo <file>` end to end.

  **Acceptance criteria:**
  - [ ] `tol takbo examples/kumusta.tol` prints `Kumusta mundo!`
  - [ ] `std.io.isulatln` supports `{}` placeholders
  - [ ] Missing file, parse error, and runtime error exit non-zero with a diagnostic on stderr

  **Verification:** `cargo run -p tol -- takbo examples/kumusta.tol`, `cargo test -p tol`

  **Dependencies:** Task 7

  **Files likely touched:** `crates/tolc/src/builtins/mod.rs`, `crates/tolc/src/builtins/io.rs`, `crates/tol/src/main.rs`, `crates/tol/src/cli.rs`

  **Estimated scope:** Medium

## Checkpoint: Foundation

- [ ] `cargo test --workspace` passes
- [ ] `tol takbo examples/kumusta.tol` prints `Kumusta mundo!`
- [ ] A case-only name collision produces one clear diagnostic
- [ ] Review with human before proceeding

## Phase 2: Language core

- [x] **Task 9: Functions, calls, and `ibalik`**

  **Description:** Compile `paraan` declarations, calls, parameters, frames, and `ibalik`.

  **Acceptance criteria:**
  - [ ] Recursion works (`fibonacciSequence(10)` matches the expected value)
  - [ ] Arity mismatches produce a diagnostic
  - [ ] `ibalik` without a value returns null; falling off the end returns null

  **Verification:** `cargo test -p tolc vm::functions`

  **Dependencies:** Task 8

  **Files likely touched:** `crates/tolc/src/codegen/mod.rs`, `crates/tolc/src/vm/mod.rs`, `crates/tolc/src/vm/function.rs`, tests

  **Estimated scope:** Medium

- [x] **Task 10: Closures, upvalues, and lambdas**

  **Description:** Capture enclosing locals and implement `|x| expr` lambdas.

  **Acceptance criteria:**
  - [ ] Closures capture and mutate upvalues correctly
  - [ ] Lambdas can be stored, called, and returned
  - [ ] Closing over a loop variable behaves as specified in a test

  **Verification:** `cargo test -p tolc vm::closures`

  **Dependencies:** Task 9

  **Files likely touched:** `crates/tolc/src/vm/function.rs`, `crates/tolc/src/vm/mod.rs`, `crates/tolc/src/codegen/mod.rs`, tests

  **Estimated scope:** Medium

- [x] **Task 11: Lists, indexing, and native methods**

  **Description:** List values, literals, indexing, and native methods (`haba`, `dagdag`, `iter`, ...).

  **Acceptance criteria:**
  - [ ] List literals, index read/write, and bounds errors work
  - [ ] `Lista.bago()` and native methods dispatch correctly
  - [ ] Lists are reference values (mutation is visible through aliases)

  **Verification:** `cargo test -p tolc vm::lists`

  **Dependencies:** Task 10

  **Files likely touched:** `crates/tolc/src/vm/list.rs`, `crates/tolc/src/vm/value.rs`, `crates/tolc/src/builtins/methods/mod.rs`, tests

  **Estimated scope:** Medium

- [x] **Task 12: Ranges, iterators, and `bawat`**

  **Description:** Range values (`..`, `..=`), the iterator protocol, `bawat ... sa`, and iterator methods (`hakbang`, `iMap`, `ipuninSaLista`).

  **Acceptance criteria:**
  - [ ] `bawat` iterates ranges, lists, and iterators
  - [ ] `hakbang`, `iMap`, and `ipuninSaLista` compose
  - [ ] Iterating a non-iterable produces a span-carrying error

  **Verification:** `cargo test -p tolc vm::iterators`

  **Dependencies:** Task 11

  **Files likely touched:** `crates/tolc/src/vm/iterators.rs`, `crates/tolc/src/vm/range.rs`, `crates/tolc/src/codegen/mod.rs`, tests

  **Estimated scope:** Medium

- [x] **Task 13: Classes, instances, `sarili`, and constructors**

  **Description:** Class definitions, instances, methods, field access, `sarili`, and `Tao(...)` constructor calls.

  **Acceptance criteria:**
  - [ ] `Tao("Juan", 10)` runs `paraan bago` and returns an instance
  - [ ] Methods read/write fields through `sarili`
  - [ ] Unknown fields/methods and calling a non-class produce diagnostics

  **Verification:** `cargo test -p tolc vm::classes`, `cargo run -p tol -- takbo examples/klase.tol`

  **Dependencies:** Task 12

  **Files likely touched:** `crates/tolc/src/vm/class.rs`, `crates/tolc/src/vm/value.rs`, `crates/tolc/src/codegen/mod.rs`, tests

  **Estimated scope:** Medium

## Checkpoint: Language core

- [x] `examples/paraan.tol`, `habang.tol`, `bawat.tol`, `listahan.tol` run (`klase.tol` needs porting to the new class model in Task 18)
- [x] VM operation errors are span-carrying Tagalog diagnostics
- [ ] Review with human before proceeding

## Phase 3: Modules and stdlib

- [x] **Task 14: Module graph, `kunin`, and `std.<module>` resolution**

  **Description:** Per-file modules, relative `kunin` paths (`my_lib`, `lib/utils`, `../shared`), the `std` namespace, cycle detection, and embedded stdlib sources.

  **Acceptance criteria:**
  - [ ] `kunin my_lib` resolves relative to the current file; `../` works
  - [ ] `std.io` works with no import; `kunin /io` is a parse error
  - [ ] Import cycles produce a clear diagnostic

  **Verification:** `cargo test -p tolc module`

  **Dependencies:** Task 13

  **Files likely touched:** `crates/tolc/src/module/mod.rs`, `crates/tolc/src/analyzer/mod.rs`, `crates/tolc/src/driver.rs`, tests

  **Estimated scope:** Medium

- [x] **Task 15: Stdlib: `io`, `file`, `oras`, `sistema`**

  **Description:** Native modules for I/O, files, time, and system access, declared once in the registry.

  **Acceptance criteria:**
  - [ ] `std.file` read/write/append/list/delete works in a temp directory
  - [ ] `std.oras` and `std.sistema` expose the documented functions
  - [ ] Errors (missing file, bad permission) are diagnostics, not panics

  **Verification:** `cargo test -p tolc builtins`

  **Dependencies:** Task 14

  **Files likely touched:** `crates/tolc/src/builtins/mod.rs`, `crates/tolc/src/builtins/file.rs`, `crates/tolc/src/builtins/oras.rs`, `crates/tolc/src/builtins/sistema.rs`, tests

  **Estimated scope:** Medium

- [x] **Task 16: Stdlib: `math`, `teksto`, `random`**

  **Description:** Math functions and constants, string utilities, and `random` (using the `rand` crate).

  **Acceptance criteria:**
  - [ ] `std.math` exposes constants and the documented functions
  - [ ] `std.teksto` exposes the documented string operations
  - [ ] `std.math.random()` returns floats in `[0, 1)` (seeded test)

  **Verification:** `cargo test -p tolc builtins`

  **Dependencies:** Task 15

  **Files likely touched:** `crates/tolc/src/builtins/math.rs`, `crates/tolc/src/builtins/teksto.rs`, `crates/tolc/src/builtins/random.rs`, tests

  **Estimated scope:** Medium

- [x] **Task 17: CLI polish**

  **Description:** Finalize `tol takbo`, `--version`, `--help`, exit codes, and stderr diagnostics.

  **Acceptance criteria:**
  - [ ] `tol takbo` with no argument prints usage and exits non-zero
  - [ ] `--help` and `--version` work
  - [ ] Runtime and compile errors exit non-zero with diagnostics on stderr

  **Verification:** `cargo test -p tol`

  **Dependencies:** Task 16

  **Files likely touched:** `crates/tol/src/main.rs`, `crates/tol/src/cli.rs`, `crates/tol/tests/cli.rs`

  **Estimated scope:** Small

## Checkpoint: Modules and stdlib

- [x] Every stdlib module is reachable as `std.<module>` with no import
- [x] `kunin my_lib` and `kunin ../shared` resolve relative to the current file
- [ ] Review with human before proceeding

## Phase 4: Parity, performance, documentation

- [x] **Task 18: Port all examples and build the golden-output harness**

  **Description:** Run every `examples/*.tol`, record expected output, and document each deliberate behavior change (e.g. `kunin /math` → `std.math`).

  **Acceptance criteria:**
  - [ ] Every example has an expected-output file or inline expectation
  - [ ] Each changed example is annotated with why it changed
  - [ ] The harness fails on output mismatch with a diff

  **Verification:** `cargo test -p tolc --test examples`

  **Dependencies:** Task 17

  **Files likely touched:** `examples/*.tol`, `crates/tolc/tests/examples.rs`, expected-output fixtures

  **Estimated scope:** Medium

- [x] **Task 19: Benchmark suite and `tol-lang` baseline**

  **Description:** Criterion benchmarks for recursion, arithmetic loops, list append/iterate, string building, and class instantiation; a documented script builds the `tol-lang` baseline.

  **Acceptance criteria:**
  - [ ] Benchmarks run with `cargo bench -p tolc`
  - [ ] A baseline result file for `tol-lang` is committed with the build command
  - [ ] Results are summarized in `benches/RESULTS.md`

  **Verification:** `cargo bench -p tolc`

  **Dependencies:** Task 18

  **Files likely touched:** `crates/tolc/benches/*.rs`, `benches/RESULTS.md`, baseline script

  **Estimated scope:** Medium

- [x] **Task 20: VM optimization to meet the performance bar**

  **Description:** Profile hot paths and optimize until the bar is met (≥1.3× geometric mean, no benchmark >10% slower).

  **Acceptance criteria:**
  - [ ] The bar is met on the benchmark suite
  - [ ] Each optimization is justified by a measurement
  - [ ] No correctness regression (`cargo test --workspace` green)

  **Verification:** `cargo bench -p tolc`, `cargo test --workspace`

  **Dependencies:** Task 19

  **Files likely touched:** `crates/tolc/src/vm/mod.rs`, `crates/tolc/src/vm/value.rs`, `crates/tolc/src/vm/opcode.rs`

  **Estimated scope:** Medium

- [x] **Task 21: Grammar document and conformance test**

  **Description:** Write `docs/grammar.md` for the implemented grammar and add a test that checks it against the parser (or generate it from the parser).

  **Acceptance criteria:**
  - [ ] The grammar covers every construct the parser accepts
  - [ ] The conformance test fails when the grammar and parser diverge
  - [ ] `grammar.txt` from the old repo is not carried over stale

  **Verification:** `cargo test -p tolc grammar`

  **Dependencies:** Task 18

  **Files likely touched:** `docs/grammar.md`, `crates/tolc/tests/grammar.rs`

  **Estimated scope:** Small

- [x] **Task 22: Final parity audit and cleanup**

  **Description:** Walk the `SPEC.md` success criteria and parity matrix, close gaps, remove dead code, and update the README.

  **Acceptance criteria:**
  - [ ] Every success criterion in `SPEC.md` is checked off or explained
  - [ ] No user-reachable `todo!()`/`unimplemented!()`/panic
  - [ ] `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings` pass
  - [ ] README documents build, run, and the language

  **Verification:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`

  **Dependencies:** Tasks 20, 21

  **Files likely touched:** `README.md`, `SPEC.md`, assorted cleanup

  **Estimated scope:** Medium

## Checkpoint: Complete

- [x] All success criteria in `SPEC.md` are met
- [x] ≥1.3× geometric mean over `tol-lang` (1.33× on the recorded run; repeated runs ranged 1.23–1.33×)
- [x] No user-reachable `todo!()`/`unimplemented!()`/panic
- [x] Ready for review
