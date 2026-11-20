# Next Slice

Earlier slices (R1, R2, R3) are tracked in `docs/ROADMAP.md`.

## R4.1 — float literal + Value::Float (complete)

- [x] `1.5` lexes as a float value.
- [x] float Display/Debug is stable.
- [x] equality and truthiness behavior documented.
- [x] permanent tests in `tests/float_test.rs`.
- [x] native backend rejects floats with a clear error.
- [x] full suite green.
- [x] commit with R4.1.

## R4.2 — mixed arithmetic and numeric comparison (complete)

- [x] `celi`/`lata`/`kuzi`/`gusha` promote to float
- [x] comparisons compare int/float numerically
- [x] mixed numeric equality; `numberp` accepts floats
- [x] VM ALU opcodes use the same promotion rules
- [x] permanent tests in `tests/float_test.rs`
- [x] full `cargo test` green, commit with R4.2

## R4.3 — numeric builtins accept floats (complete)

- [x] `abs`, `max`, `min`, rounding, `expt`, `sqrt` accept floats
- [x] `mod` on floats uses truncated `%`; zero divisor is a clean error
- [x] sign predicates accept floats; `evenp`/`oddp` stay integer-only
- [x] fixed the pre-existing `sqrt`/`random` builtin-index mismatch
- [x] permanent tests in `tests/float_test.rs`
- [x] full `cargo test` green, commit with R4.3

## R4.4 — variadic arithmetic with identity values (complete)

- [x] `celi`/`kuzi` identities and left folds
- [x] unary `lata` negation and unary `gusha` reciprocal
- [x] clean arity errors for `(lata)` and `(gusha)`
- [x] zero divisor anywhere in a fold is a clean error
- [x] mixed int/float folds use R4.2 promotion
- [x] calls accept up to 54 arguments (register-file limit); larger calls fail
      with a clean compiler error
- [x] permanent tests in `tests/float_test.rs`
- [x] full `cargo test` green, commit with R4.4

## R4.5 — bitwise operations (complete)

- [x] `logand`/`logior`/`logxor` variadic with identities `-1`/`0`/`0`
- [x] unary `lognot`
- [x] `ash` left/right arithmetic shift with >63 count handling
- [x] floats and non-numbers raise clean type errors
- [x] permanent tests in `tests/bitwise_test.rs`
- [x] full `cargo test` green, commit with R4.5

## Next: R4.6 — integer overflow policy

Today plain `+`/`-`/`*` overflow panics as an internal Rust panic in debug and
wraps in release. Make integer overflow a clean MITA runtime error instead.

Policy:
- `celi`/`lata`/`kuzi` use checked i64 arithmetic; overflow raises
  `(error "overflow" "...")` via `RuntimeError` kind `overflow`.
- Unary negation of `i64::MIN` overflows; division/remainder of `i64::MIN` by
  `-1` overflows.
- `abs` of `i64::MIN` overflows.
- `expt` with an out-of-range or non-finite integer result overflows instead of
  saturating.
- Float paths keep IEEE behavior; only promotion-free integer paths use checked
  arithmetic.
- `ash` remains explicitly wrapping/low-64-bit and is documented as such.

Acceptance:
- [ ] `(celi 9223372036854775807 1)` is a clean overflow error
- [ ] `(lata (lata 9223372036854775807) 1)` constructs `i64::MIN`; negating it
      is a clean overflow error
- [ ] `(kuzi 9223372036854775807 2)` is a clean overflow error
- [ ] `(abs (lata (lata 9223372036854775807) 1))` is a clean overflow error
- [ ] normal integer and float arithmetic is unchanged
- [ ] permanent tests in `tests/bitwise_test.rs` or `tests/float_test.rs`
- [ ] full `cargo test` green, commit with R4.6
