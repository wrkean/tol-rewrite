# Spec: Tol Rewrite (`tol-rewrite`)

**Status:** Draft for approval
**Author:** Keanne Barraca
**Supersedes:** the internals of `tol-lang` (kept only as a behavioral reference)

## Objective

Rebuild the Tol programming language from scratch in this repository as a full replacement for `tol-lang`.

Tol keeps its identity:

- Tagalog keywords and an indentation-based grammar.
- Beginner-first: readable, predictable, no ceremony.

Everything else is open to redesign: lexer, parser, analyzer, bytecode compiler, VM, module system, stdlib, and CLI.

### Goals

1. **Full replacement.** Feature parity with `tol-lang` on the language surface: variables, functions, classes, control flow, modules, stdlib, CLI.
2. **Redesigned internals.** A clean pipeline: lex → parse → analyze → codegen → VM.
3. **Dynamically typed.** Values carry their types at runtime; the VM owns operation checks and reports clear errors. No static type checker.
4. **Bytecode VM.** The execution model stays a stack-based bytecode VM.
5. **Measurably faster.** Benchmarked against `tol-lang` on identical programs, not judged by vibes.
6. **No case-only name collisions.** `Teksto` and `teksto` must never be two different things. One simple rule, enforced by the compiler.
7. **Beginner-friendly.** Every design decision must be explainable in one sentence to someone learning to program.

### Non-goals

- Bug-for-bug fidelity to the old implementation.
- Reusing the old tests verbatim (they are ported as intent).
- Preserving the old internal architecture.
- Adding major new language features beyond parity in v1 (e.g. exception handling, generics, inheritance).

### User

The language author, and people learning to program with Tol.

## Decisions locked by the interview

| Decision | Value |
|---|---|
| Syntax identity | Tagalog keywords + indentation scoping |
| Execution model | Bytecode VM |
| Type system | Dynamic |
| Scope | Full replacement |
| Performance | Measurably faster than `tol-lang`, benchmarked |
| Naming | Case-only distinctions eliminated, beginner-friendly |
| Acceptance | Every `examples/` program runs again (unchanged or deliberately updated) |

## Assumptions I'm making

1. **Rust 2024**, same toolchain as `tol-lang`.
2. **Cargo workspace** with `crates/tolc` (compiler + VM library) and `crates/tol` (CLI binary).
3. **CLI:** `tol takbo <file.tol>` runs a file, and `tol repl` opens a persistent interactive session.
4. **Keep `miette`** for span diagnostics.
5. **The stdlib ships with the binary** (embedded) so installation is one file and `TOL_STDLIB` is not required.
6. **User-facing messages are Tagalog**; compiler internals and code identifiers are English.
7. **Old `examples/` are the compatibility corpus**, updated only where this spec deliberately changes behavior.
8. **The old repo is read-only reference.** Nothing is copied wholesale.

→ Correct any of these now, or I proceed with them.

## Tech stack

- **Language:** Rust, edition 2024.
- **Core compiler + VM:** standard library only.
- **CLI:** `clap` (derive).
- **Diagnostics:** `miette` with fancy spans (or a hand-rolled renderer; open question).
- **Benchmarks:** `criterion` as a dev-dependency (ask first before adding).
- **Random:** the `rand` crate for the stdlib `random` module.
- No `phf`; the core compiler and VM use the standard library only.

## Commands

```sh
# Build
cargo build --release

# Test
cargo test --workspace

# Lint / format
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings

# Run a program
cargo run -p tol --release -- takbo examples/kumusta.tol

# Interactive session
cargo run -p tol --release -- repl

# Benchmarks (rewrite vs. tol-lang baseline)
cargo bench -p tolc
```

## Project structure

```
Cargo.toml           Workspace manifest
crates/
  tolc/              Compiler + VM library
    src/
      driver.rs      Orchestrates load → compile → run
      lexer/         Tokens, indentation, spans
      parser/        AST and recursive-descent parser
      analyzer/      Name resolution, scopes, module graph
      codegen/       Bytecode compiler
      vm/            Value, chunk, opcode, dispatch, frames
      builtins/      Native functions and stdlib modules
      diagnostics/   Error types, spans, miette rendering
      module/        Source loading, module registry, embedding
    tests/           Language integration and golden tests
    benches/         Benchmark programs and harness
  tol/               CLI binary
    src/main.rs
    tests/           CLI tests
stdlib/              Tol-implemented stdlib modules (embedded; may be empty in v1)
examples/            Compatibility corpus
docs/                Grammar, language guide, spec updates
SPEC.md              This document
```

## Language design decisions

These resolve the issues raised in the design critique. Each is a proposal to approve, not an accident.

### 1. Naming (resolves `Teksto` vs `teksto`)

- Identifiers are case-sensitive.
- **The compiler rejects any two names in scope that differ only by case.** One sentence to learn, one error to fix.
- **Type names are not globals.** Types are not values in the namespace, so `Teksto` (type) and `teksto` (module) cannot collide. Only modules and ordinary values share the namespace.
- Stdlib names are reviewed once so that no pair differs only by case.
- The language stays case-sensitive; it does not become case-insensitive.

### 2. Type annotations are removed

- `ang x: numero` and `-> numero` are dropped from the grammar.
- `TolType` and the `DiAlam` machinery disappear.
- The type story is stated plainly: values are dynamically typed, and the VM checks operations at runtime.
- If a gradual type system is ever wanted, it is a separate, enforced feature, not decorative syntax.

### 3. One module access rule

- **The prelude holds the common I/O functions**: `isulat`, `isulatln`, and `input`, callable without a prefix.
- **Every standard library module must be imported**: `kunin file`, `kunin math`, ... and then `file.isulat(...)`. Modules: `file`, `oras`, `sistema`, `math`, `teksto`.
- **`kunin` resolves stdlib names first.** A single-segment path that matches a stdlib module imports the stdlib; anything else is a user module path relative to the current file:
  - `kunin file` → the stdlib `file` module
  - `kunin my_lib` → `./my_lib.tol`
  - `kunin lib/utils` → `./lib/utils.tol`
  - `kunin ../shared` → the parent directory
- Prelude names are fallbacks, not declarations: a user declaration may shadow one (but not differ from it only by case).
- The old `std.io` container and the `kunin /io` import are both removed.
- `kunin /...` (stdlib imports) and the unimplemented `Root` path are removed. No `todo!()` may remain on a user-reachable path.

### 4. `klase` is redesigned

- `sarili` (self) is an explicit keyword inside methods.
- `paraan bago(...)` is the constructor, invoked by calling the class: `Tao("Juan", 10)`.
- `Tao.bago(...)` is no longer the construction idiom.
- No inheritance in v1.

### 5. Grammar document is true

- `grammar.txt` is either generated from the parser or maintained by hand with a conformance test.
- A stale grammar is a bug, not documentation.

### 6. Stdlib has one source of truth

- Each native module is declared once in a registry (name, arity, docs) and the Tol-visible surface is derived from it.
- Empty `.tol` stubs full of comments are not a source of truth.
- **v1 stdlib is Rust-native** for every module (I/O, file, system, time, math, random, string, list, iterator): it keeps the performance goal honest and avoids a second implementation per function.
- A module may be written in Tol only when it needs no native access and is not on a hot path; those live in `stdlib/` and are embedded in the binary.

### 7. Error model

- v1 keeps parity: a runtime error aborts with a span-carrying diagnostic.
- Exception handling (`subukan`/`huli`) is explicitly out of scope for v1 and may be specified later.

### 8. Performance is a design input, not a cleanup

- String interning; no runtime name lookup for globals (resolved at compile time).
- A compact `Value` representation; avoid `Rc<RefCell<_>>` in hot paths unless measured.
- A deliberate dispatch strategy (e.g. computed goto-style or a tight match), chosen and benchmarked before the VM grows.
- Benchmarks cover at least: recursion (`fib`), arithmetic loops, list append/iterate, string building, class instantiation.

## Code style

Tol code (the target look):

```tol
# Ang bawat file ay isang module

klase Tao:
    paraan bago(pangalan, edad):
        sarili.pangalan = pangalan
        sarili.edad = edad

    paraan bati():
        ibalik "Kumusta, " + sarili.pangalan

ang bata = Tao("Juan", 10)
io.isulatln(bata.bati())
```

Conventions:

- Language keywords and stdlib API names are Tagalog (`paraan`, `isulatln`, `haba`).
- Internal Rust identifiers are English and describe the language concept (`expr`, `stmt`, `opcode`, `span`).
- No identifier pair differs only by case.
- `cargo fmt` is the formatting authority; clippy warnings are errors.

## Testing strategy

- **Unit tests per stage:** lexer (indentation, semicolons), parser (every construct), analyzer (scopes, modules, case collisions), codegen (opcodes), VM (values, operations).
- **Integration tests:** compile and run `.tol` programs, assert stdout and exit behavior.
- **Golden corpus:** every file in `examples/` runs and matches its expected output.
- **Error tests:** each diagnostic has a test asserting message and span.
- **Benchmarks:** compare against the `tol-lang` baseline checked into `benches/` (documented build command); results recorded in `benches/RESULTS.md`.
- Every language feature in the parity matrix has at least one integration test.

## Boundaries

- **Always:**
  - Run `cargo test`, `cargo fmt --check`, and `cargo clippy -- -D warnings` before committing.
  - Keep `examples/` green.
  - Update this spec when a decision changes, before implementing the change.
  - Benchmark any change that touches the VM hot path.
- **Ask first:**
  - Adding a dependency.
  - Changing a language syntax or stdlib API name.
  - Deleting or rewriting an old test's intent.
  - Changing the benchmark baseline or threshold.
- **Never:**
  - Commit secrets.
  - Weaken or skip tests to get green.
  - Leave a `todo!()`/`unimplemented!()` on a user-reachable path.
  - Port old architecture without a recorded decision here.

## Success criteria

1. `cargo build --release` succeeds and `cargo test` is green.
2. Every program in `examples/` runs and matches its expected output (updated only where this spec changes behavior).
3. Parity matrix is complete: variables, functions, closures/lambdas, classes, `kung`/`habang`/`bawat`, ranges, lists, iterators, modules, stdlib, CLI.
4. The benchmark suite shows the rewrite is measurably faster than `tol-lang`: ≥1.3× geometric mean, no benchmark >10% slower.
5. A program declaring two names that differ only by case fails with one clear diagnostic, covered by a test.
6. `grammar.txt` matches the parser, verified by a test.
7. The stdlib surface is generated/declared once; no stub can disagree with the implementation.
8. No user-reachable `todo!()`/`unimplemented!()`/panic.

## Resolved questions

| Question | Decision |
|---|---|
| Crate layout | Cargo workspace: `crates/tolc` (compiler + VM), `crates/tol` (CLI) |
| Diagnostics | Keep `miette` |
| Benchmark threshold | ≥1.3× geometric mean; no benchmark >10% slower |
| `kunin` syntax | Simplified: relative identifier paths, no leading `./` or `/` |
| Stdlib access | `isulat`/`isulatln`/`input` in the prelude; all modules require `kunin`; no `std` container |
| Class model | `sarili` + constructor call `Tao(...)` |
| Stdlib source | Rust-native registry in v1; Tol modules only when practical |
| Random | `rand` crate |
| Binary name | `tol` only |

No open questions at this time.
