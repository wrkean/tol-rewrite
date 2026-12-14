# Mga Halimbawa (Examples)

Each `*.tol` file is run by `crates/tol/tests/examples.rs` and its stdout is
compared with `expected/<name>.out`. `expected/<name>.in` is piped as stdin when
present.

These examples were ported from `tol-lang` and deliberately updated where the
redesign changes behavior:

| Example | Change | Why |
|---|---|---|
| all | `kunin /math` → `kunin math`; `io.isulatln` → `isulatln` | Modules are imported explicitly; common I/O functions are in the prelude |
| `listahan.tol` | `Lista.bago()` → `[]` | No type-name globals; an empty list is a list literal |
| `klase.tol` | `Tao.bago(...)` → `Tao(...)`; the constructor uses `sarili` | Classes now have an explicit constructor and `sarili` |
| `kumusta.tol` | unchanged behavior; stdin `Juan` | Golden corpus needs deterministic input |
| `kung.tol` | stdin `5`; uses `bilangNumero()` | Keeps the interactive demo, golden-testable |
| `matematika.tol` | random values printed as `totoo`/`mali` | Random output is not a stable golden value |
| `sistema.tol` | prints booleans for time/args; reads `TOL_EXAMPLE` | Timestamps and argv are not stable; the harness sets `TOL_EXAMPLE` |
