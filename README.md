# Tol

Tol (Tagalog-Oriented Language) is a small, dynamically typed programming
language with Tagalog keywords and indentation-based scoping. This repository is
a full rewrite of [`tol-lang`](https://github.com/wrkean/tol-lang): same language
identity, redesigned compiler and virtual machine.

```
lex → parse → analyze → codegen → bytecode VM
```

## Install

Prebuilt binaries for Linux, macOS, and Windows are attached to each
[release](https://github.com/wrkean/tol-rewrite/releases). To build from source,
see below.

## Build and run

```sh
cargo build --release
cargo run -p tol --release -- takbo examples/kumusta.tol
```

The CLI is `tol`:

```sh
tol takbo path/to/script.tol   # run a file
tol repl                      # interactive session
tol --version
tol --help
```

The REPL keeps globals between inputs, supports multi-line blocks (finish with
a blank line), and accepts `:quit` to exit.

## Test and benchmark

```sh
cargo test --workspace
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo bench -p tolc            # benchmarks
benches/run-baseline.sh       # compare with tol-lang (needs the old checkout)
```

Performance results live in [`benches/RESULTS.md`](benches/RESULTS.md).

## A taste of Tol

```tol
# Ang bawat file ay isang module

klase Tao:
    paraan bago(pangalan, edad):
        sarili.pangalan = pangalan
        sarili.edad = edad

    paraan bati():
        ibalik "Kumusta, " + sarili.pangalan

ang bata = Tao("Juan", 10)
isulatln(bata.bati())

ang mga_numero = [1, 2, 3]
bawat n sa mga_numero:
    isulatln("{}", n * n)
```

Core keywords: `ang` (let), `paraan` (function), `kung`/`kundi`/`kungwala`
(if/elif/else), `habang` (while), `bawat ... sa` (for each), `ibalik` (return),
`klase` (class), `sarili` (self), `kunin` (import), `totoo`/`mali` (true/false),
`at`/`o`/`di` (and/or/not), `biyakin`/`ituloy` (break/continue).

## Modules

- `isulat`, `isulatln`, and `input` are in the prelude: call them without a prefix.
- Every standard library module must be imported before use:
  `kunin file` then `file.isulat(...)`. Modules: `file`, `oras`,
  `sistema`, `math`, `teksto`.
- `kunin` also imports user modules relative to the current file:
  `kunin my_lib`, `kunin lib/utils`, `kunin ../shared`. A single-segment name
  that matches a stdlib module is the stdlib; anything else is a relative path.
- Every file is a module with its own globals.

## Naming rule

Identifiers are case-sensitive, but two names in scope may never differ only by
case (`Teksto` vs `teksto` is a compile error). Type names are not globals, so
types cannot collide with modules.

## Project layout

```
crates/tolc/   compiler and VM library
crates/tol/    the `tol` CLI
examples/      example programs and expected output
benches/       baseline comparison against tol-lang
docs/          grammar and language docs
SPEC.md        the specification
tasks/         implementation plan and task list
```

## Limits

Bytecode operands are `u16`, so one function's code and constant pool are
limited to 64K entries. Exceeding them is reported as a compile error, not a
crash.

## License

MIT, same as `tol-lang`.
