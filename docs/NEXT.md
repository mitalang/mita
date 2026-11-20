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

## Next: R4.2 — mixed arithmetic and numeric comparison

Make `celi`/`lata`/`kuzi`/`gusha` and `aba`/`unta`/`abashato`/`untashato`
accept floats, promoting an integer operand to float when the other side is a
float. Keep integer-only paths producing `Value::Number`.

Acceptance:
- [ ] `(celi 1.5 2)` → `3.5`, `(celi 2 1.5)` → `3.5`
- [ ] `(lata 5 1.5)` → `3.5`, `(kuzi 2 1.5)` → `3.0`
- [ ] `(gusha 3.0 2)` → `1.5`; division by zero is a clean runtime error
- [ ] `(aba 1 1.5)` → `da`, `(untashato 2.0 2)` → `da`
- [ ] `(shato 1 1.0)` → `da`; `(shato 1.0 1)` → `da`
- [ ] mixed comparisons return `da`/`nye`, never floats
- [ ] integer-only arithmetic still returns `Number`
- [ ] `Value::as_number` keeps rejecting floats for integer-only call sites;
      add a separate float-aware helper
- [ ] permanent tests in `tests/float_test.rs`
- [ ] full `cargo test` green, commit with R4.2
