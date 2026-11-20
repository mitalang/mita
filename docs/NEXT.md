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

## R5.3 — string/symbol conversions (complete)

- [x] variadic `string=?`
- [x] strict `string->symbol` / `symbol->string`
- [x] `number->string` with stable integer/float formatting
- [x] clean type and arity errors
- [x] permanent tests in `tests/char_test.rs`
- [x] full `cargo test` green, commit with R5.3

## Next: R5.4 — display vs write and format

Add explicit output builtins so programs can choose machine-readable versus
human-readable output. `beru` stays the line-oriented debug printer.

- `(display x ...)` writes args separated by spaces, no trailing newline.
  Strings print raw (no quotes), chars print as the bare character, symbols
  print bare, other values use the normal printer.
- `(write x ...)` writes args separated by spaces, no trailing newline, using
  the machine-readable printer (strings quoted, chars as `#\a`).
- `(format control arg ...)` returns a string. Support `~a` (display style),
  `~s` (write style), `~~`, and `~%` (newline). Extra args are ignored; missing
  args use `nil` display. No width/precision directives yet.
- Both return `nil`.
- Native backend does not need these builtins in this slice; VM only.

Acceptance:
- [ ] `(display "hi")` prints `hi` with no quotes/newline
- [ ] `(write "hi")` prints `"hi"` with quotes
- [ ] `(display #\a)` prints `a`; `(write #\a)` prints `#\a`
- [ ] `(display "a" "b")` prints `a b`
- [ ] `(format "~a/~s" "x" "x")` → `"x/\"x\""`
- [ ] `(format "~a~%b" 1)` → `"1\nb"`
- [ ] `(format "~~")` → `"~"`
- [ ] `(format 1)` is a clean type error
- [ ] CLI stdout tests in `tests/char_test.rs`
- [ ] full `cargo test` green, commit with R5.4
