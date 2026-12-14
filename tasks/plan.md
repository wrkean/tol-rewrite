# Implementation Plan: Tol Rewrite

## Overview

Build `tol-rewrite` as a Cargo workspace: `crates/tolc` (compiler + bytecode VM library) and `crates/tol` (CLI). The pipeline is lex → parse → analyze → codegen → VM, matching the spec in `SPEC.md`. Work proceeds in vertical slices: first a minimal end-to-end "hello world" through the whole pipeline, then language features, then modules and stdlib, then example parity and performance.

Task list target: `tasks/todo.md` (default; no external tracker designated).

## Architecture Decisions

- **Workspace layout:** `crates/tolc` is the library; `crates/tol` is a thin CLI binary depending on `tolc`.
- **Pipeline modules inside `tolc`:** `lexer`, `parser`, `analyzer`, `codegen`, `vm`, `builtins`, `diagnostics`, `module`, `driver`.
- **Dynamic typing:** values carry their type; the VM owns operation checks. No type annotations, no `TolType`.
- **Bytecode VM:** stack-based, `Chunk` + `OpCode` + frames.
- **Value representation decided early (Task 6)** and benchmarked before the VM grows: compact enum, interned strings, no `Rc<RefCell<_>>` in hot paths without measurement.
- **Diagnostics:** `miette` with spans; user-facing messages in Tagalog.
- **Modules:** stdlib always `std.<module>`; `kunin` for user files only, relative paths.
- **Stdlib:** Rust-native registry in v1 (single source of truth per module).
- **Naming:** compiler rejects two in-scope names differing only by case; type names are not globals.
- **Classes:** `sarili` + constructor call `Tao(...)`.
- **Tests:** unit tests per stage, integration/golden tests for examples, benchmarks against `tol-lang`.

## Task List

### Phase 1: Foundation and first vertical slice

- [x] Task 1: Workspace skeleton
- [x] Task 2: Diagnostics and spans
- [x] Task 3: Lexer
- [x] Task 4: AST and parser
- [x] Task 5: Analyzer with scope resolution and the case-collision rule
- [x] Task 6: Value, chunk, and opcode foundations (benchmarked)
- [x] Task 7: Codegen and VM for expressions, variables, and control flow
- [x] Task 8: Builtin registry, `std.io`, and the CLI `takbo` command

### Checkpoint: Foundation

- [x] `cargo test --workspace` passes
- [x] `tol takbo examples/kumusta.tol` prints `Kumusta mundo!`
- [x] A case-only name collision produces one clear diagnostic
- [x] Review with human before proceeding

### Phase 2: Language core

- [x] Task 9: Functions, calls, and `ibalik`
- [x] Task 10: Closures, upvalues, and lambdas
- [x] Task 11: Lists, indexing, and native methods
- [x] Task 12: Ranges, iterators, and `bawat`
- [x] Task 13: Classes, instances, `sarili`, and constructors

### Checkpoint: Language core

- [x] `examples/paraan.tol`, `habang.tol`, `bawat.tol`, `listahan.tol`, `klase.tol` run
- [x] VM operation errors are span-carrying Tagalog diagnostics
- [x] Review with human before proceeding

### Phase 3: Modules and stdlib

- [x] Task 14: Module graph, `kunin`, and `std.<module>` resolution
- [x] Task 15: Stdlib: `io`, `file`, `oras`, `sistema`
- [x] Task 16: Stdlib: `math`, `teksto`, `random`
- [x] Task 17: CLI polish (`takbo`, `--version`, exit codes)

### Checkpoint: Modules and stdlib

- [x] Every stdlib module is reachable as `std.<module>` with no import
- [x] `kunin my_lib` and `kunin ../shared` resolve relative to the current file
- [x] Review with human before proceeding

### Phase 4: Parity, performance, documentation

- [x] Task 18: Port all examples and build the golden-output harness
- [x] Task 19: Benchmark suite and `tol-lang` baseline
- [x] Task 20: VM optimization to meet the performance bar
- [x] Task 21: Grammar document and conformance test
- [x] Task 22: Final parity audit and cleanup

### Checkpoint: Complete

- [x] All success criteria in `SPEC.md` are met
- [x] ≥1.3× geometric mean over `tol-lang` (recorded: 1.33×; repeated runs 1.23–1.33×)
- [x] No user-reachable `todo!()`/`unimplemented!()`/panic
- [x] Ready for review

## Risks and Mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| Performance bar missed late | High | Decide and benchmark the `Value` representation in Task 6; optimize with measurements from Task 19, not guesses |
| Scope of "full replacement" expands | High | Feature parity only in v1; exceptions, inheritance, generics stay out |
| Old examples encode removed behavior (`std.io` vs `kunin`, annotations) | Medium | Update examples deliberately and record each change in the golden harness |
| VM grows before the `Value` layout is settled | Medium | Task 6 is a hard gate before codegen/VM feature work |
| Workspace churn | Low | Keep `tolc` self-contained; CLI stays thin |
| `miette` cost leaks into the hot path | Low | Diagnostics are error-only; benchmark confirms |

## Open Questions

None. See the resolved-decisions table in `SPEC.md`.
