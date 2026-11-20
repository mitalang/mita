# Next Slice

## R3.1 — import / export / load

Status: complete

Goal: add top-level `(import "path")` compile-time loading with a cache, and
accept `(export name...)` inside modules.

Acceptance:
- [x] `(import "<abs path>")` loads and compiles a `.mita` file in the current
      compiler/module context.
- [x] Importing the same path twice compiles it once (cache).
- [x] Imported files may declare their own `(module ...)`.
- [x] Imported files with unqualified `sada` inside a module body are prefixed
      with the importer's module.
- [x] `(export name...)` is accepted inside modules.
- [x] Missing import path is a clean compile-time error.
- [x] Permanent tests in `tests/module_test.rs`.
- [x] Full `cargo test` green.
- [x] Commit with `R3.1` in the message.
- [x] Update `docs/ROADMAP.md` and this file.

## R4.1 — float literal + Value::Float (complete)

- [x] `1.5` lexes as a float value.
- [x] float Display/Debug is stable.
- [x] equality and truthiness behavior documented.
- [x] permanent tests in `tests/float_test.rs`.
- [x] native backend rejects floats with a clear error.
- [x] full suite green.
- [x] commit with R4.1.

## R4.3 — numeric builtins accept floats (complete)

- [x] `abs`, `max`, `min`, rounding, `expt`, `sqrt` accept floats
- [x] `mod` on floats uses truncated `%`; zero divisor is a clean error
- [x] sign predicates accept floats; `evenp`/`oddp` stay integer-only
- [x] fixed the pre-existing `sqrt`/`random` builtin-index mismatch
- [x] permanent tests in `tests/float_test.rs`
- [x] full `cargo test` green, commit with R4.3

## Next: R4.4 — variadic arithmetic with identity values

Make `celi`, `lata`, `kuzi`, and `gusha` variadic with standard identities,
keeping the R4.2 promotion rules.

Policy choices:
- `(celi)` → `0`; `(celi x)` → `x`; `(celi a b ...)` folds left.
- `(kuzi)` → `1`; `(kuzi x)` → `x`; `(kuzi a b ...)` folds left.
- `(lata)` is a clean arity error; `(lata x)` → `0 - x`; `(lata a b ...)`
  folds left.
- `(gusha)` is a clean arity error; `(gusha x)` → reciprocal as a float
  (`(gusha 4)` → `0.25`); `(gusha a b ...)` folds left. A zero divisor anywhere
  is a clean division-by-zero error.
- Mixed int/float folds use the R4.2 promotion rules.
- Builtin calls are currently limited to 7 arguments by the 3-bit `funct3`
  count; document the limit and test up to 7. Widening it is a separate ISA
  slice.
- `mod` and comparisons stay binary.

Acceptance:
- [ ] `(celi)` → `0`, `(celi 5)` → `5`, `(celi 1 2 3)` → `6`
- [ ] `(kuzi)` → `1`, `(kuzi 2 3 4)` → `24`
- [ ] `(lata)` is a clean arity error, `(lata 5)` → `-5`, `(lata 5 1 2)` → `2`
- [ ] `(gusha 4)` → `0.25`, `(gusha 8 2 2)` → `2`
- [ ] `(celi 1 2.5 3)` → `6.5`, `(kuzi 2 1.5 2)` → `6.0`
- [ ] division by zero in any fold position is a clean error
- [ ] integer-only folds stay integer
- [ ] permanent tests in `tests/float_test.rs`
- [ ] full `cargo test` green, commit with R4.4
