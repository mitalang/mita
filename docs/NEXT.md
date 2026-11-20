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

## R4.6 — integer overflow policy (complete)

- [x] checked i64 add/sub/mul/div/rem/abs/neg
- [x] overflow is a clean `overflow` runtime error
- [x] `expt` rejects non-finite/out-of-range integer results
- [x] float paths unchanged; `ash` stays explicitly wrapping
- [x] permanent tests in `tests/bitwise_test.rs`
- [x] full `cargo test` green, commit with R4.6

## R5.1 — char type and char literals (complete)

- [x] `#\a`, named chars, `#\xNN`, and arbitrary single chars
- [x] `Value::Char(char)` with stable display
- [x] char-vs-char equality; strings/numbers are not equal
- [x] chars survive quote and list construction
- [x] native rejects char literals with a clear error
- [x] permanent tests in `tests/char_test.rs`
- [x] full `cargo test` green, commit with R5.1

## R5.2 — Unicode-safe string access (complete)

- [x] `string_length` counts chars, not bytes
- [x] `string_ref` returns `Value::Char` by char index
- [x] `substring` slices by char indices, optional end
- [x] out-of-range and type/arity errors are clean
- [x] permanent tests in `tests/char_test.rs`
- [x] full `cargo test` green, commit with R5.2

## Next: R5.3 — string/symbol conversions

Add the basic conversion and comparison builtins. Keep the existing
`sys_string_*` helpers untouched.

- `(string=? a b ...)` compares strings; variadic, true when all are equal;
  non-strings are type errors.
- `(string->symbol s)` returns a symbol whose name is `s`.
- `(symbol->string sym)` returns a string; non-symbols are type errors.
- `(number->string n)` uses the same stable formatting as printing:
  integers exact, floats shortest round-trip.
- `(char->string ch)` and `(string->char s)`? Not in this slice; defer.

Acceptance:
- [ ] `(string=? "a" "a")` → `da`; `(string=? "a" "b")` → `nye`
- [ ] `(string=? "a" "a" "a")` → `da`; `(string=? "a" "a" "b")` → `nye`
- [ ] `(string=? "a" 1)` is a clean type error
- [ ] `(symbol->string (string->symbol "foo"))` → `"foo"`
- [ ] `(string->symbol 1)` and `(symbol->string "foo")` are clean type errors
- [ ] `(number->string 42)` → `"42"`; `(number->string 1.5)` → `"1.5"`
- [ ] `(number->string "x")` is a clean type error
- [ ] permanent tests in `tests/char_test.rs`
- [ ] full `cargo test` green, commit with R5.3
