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

## Next: R4.1 — float literal + Value::Float

Add `Value::Float(f64)`, float literals in the lexer/parser, printing, and
basic tests. Arithmetic promotion is R4.2. Keep native backend parity deferred.

Acceptance:
- [ ] `1.5` lexes as a float value.
- [ ] float Display/Debug is stable.
- [ ] equality and truthiness behavior documented.
- [ ] permanent tests.
- [ ] full suite green.
- [ ] commit with R4.1.
