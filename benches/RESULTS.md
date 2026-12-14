# Performance Results

## Method

`benches/run-baseline.sh` builds both implementations in release mode and
times the same programs with the same binary invocation, best of 3 wall-clock
runs on the same machine. Programs live in `benches/programs/` (fib 27, a 10M
iteration loop, 1M list appends). The baseline is `tol-lang` 0.1.0 built from
`~/Github/tol-lang` (`TOL_LANG_DIR` overrides the path).

The raw output is committed in `benches/tol-lang-baseline.txt`.

## Results (recorded run)

| Program | `tol-lang` | `tol-rewrite` | Speedup |
|---|---:|---:|---:|
| `fib(27)` | 67 ms | 51 ms | 1.31× |
| list append ×1M | 175 ms | 118 ms | 1.48× |
| loop ×10M | 1050 ms | 868 ms | 1.21× |
| **Geometric mean** | | | **1.33×** |

**Caveat:** wall-clock timings at this granularity are noisy. Repeated runs
ranged from roughly **1.23× to 1.33×** geometric mean. The 1.3× bar is met
within measurement noise, not comfortably, and the loop benchmark is the
weakest at ~1.2×.

## Criterion (new implementation only)

`cargo bench -p tolc`, after the optimizations:

| Benchmark | Time |
|---|---:|
| `language/fib_22` | 4.59 ms |
| `language/loop_1m` | 87.4 ms |
| `language/list_100k` | 11.7 ms |
| `language/string_10k` | 1.58 ms |

## Optimizations applied

- Cache the current chunk per frame instead of cloning the closure `Rc` on
  every instruction.
- Compute diagnostic spans lazily, only on the error path.
- Cache the frame base, module id, and global base in the run loop.
- Shrink `Value` from 24 to 16 bytes by storing strings as `Rc<Box<str>>`
  (thin pointer).
- Flatten all module globals into one `Vec` with cached module bases.
- Inline the hot value operations and stack accessors; preallocate stack and
  frames.
- Do not allocate an argument vector for Tol closure calls.

## Rejected after measurement

- An opcode decode table: LLVM already generates an efficient decode from the
  comparison chain, and the table measured slightly slower.
- `lto = "thin"` with `codegen-units = 1`: measurably slower (fib 5.36 ms,
  loop 95.6 ms), so it was reverted.
