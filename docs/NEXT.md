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

## R4.3 — numeric builtins accept floats

Extend the remaining numeric builtins so they accept floats with the same
promotion rules as R4.2: `mod`, `abs`, `max`, `min`, `floor`, `ceiling`,
`truncate`, `round`, `expt`, `sqrt`, `zerop`, `plusp`, `minusp`.

Policy choices:
- Integer inputs keep returning `Value::Number` (no accidental float results).
- Float inputs return `Value::Float` where the result is fractional; `zerop`,
  `plusp`, `minusp` keep returning `da`/`nye`.
- `mod` with two integers keeps the current integer remainder; with a float it
  uses `f64::rem_euclid` semantics or `%` — pick one, document it, and test it.
- `evenp`/`oddp` remain integer-only and raise a clean type error on floats.
- Division by zero and NaN behavior stay clean runtime errors where sensible.

Acceptance:
- [ ] `(abs -1.5)` → `1.5` (negative floats are reachable via arithmetic)
- [ ] `(max 1 2.5)` → `2.5`, `(min 1 2.5)` → `1`
- [ ] `(floor 2.7)` → `2.0`, `(ceiling 2.1)` → `3.0`
- [ ] `(sqrt 2.0)` returns a float approximation; `(sqrt 4)` keeps the integer path
- [ ] `(zerop 0.0)` → `da`, `(plusp 0.5)` → `da`, `(minusp -0.5)` → `da`
- [ ] `(mod 5.5 2)` documented and tested
- [ ] `(evenp 1.5)` is a clean type error
- [ ] permanent tests in `tests/float_test.rs`
- [ ] full `cargo test` green, commit with R4.3
