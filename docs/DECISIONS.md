# Autonomous Decisions

Default choices for the implementation loop. If a decision is not listed here,
choose the smallest change consistent with the existing VM/compiler architecture
and the roadmap, write it down here, and continue.

## Process

- Every slice: failing test first → minimal implementation → `cargo test` →
  commit → update `docs/ROADMAP.md` and `docs/NEXT.md`.
- Do not ask questions; record choices in this file.
- Never commit `CONTRIBUTING.md` or `docs/research/` unless the user explicitly
  says they are part of the work.
- Keep the working tree focused; stage only files for the current slice.

## R3 modules

- Module syntax: `(module name form...)`, top-level only.
- Definitions are stored as `name/binding` globals.
- Module-local unqualified resolution wins over globals/builtins.
- `import` path is a string; relative paths resolve from the process CWD.
- Import cache key is the path string as written.
- `export` is currently an accepted declaration; visibility enforcement is
  deferred to R3.2.
- Nested modules are rejected.
- Macros are still global; module-scoped macros are deferred.

## R4 numbers

- Add f64 as `Value::Float`; keep integers exact.
- Mixed arithmetic promotes to float.
- Bignum/rational/complex are later slices.
- Native backend parity for floats is deferred until the VM semantics are
  stable.

## R5 strings/chars

- Add a distinct char value before changing string indexing.
- Unicode-safe operations take precedence over byte-compatible fast paths.
- `format`/ports are later slices.

## R6 containers

- Vectors are mutable `Rc<RefCell<Vec<Value>>>`.
- Hash tables are keyed by structural equality for now.
- `apply`/`eval`/`read` come after the data types.

## R8/R9 runtime

- Prefer a cycle collector before changing VM frame layout.
- Native parity follows VM semantics; do not invent native-only behavior.
- A native feature is only “done” when the VM equivalent has a test.

## General

- No new dependencies unless the spec explicitly requires them.
- Keep public behavior documented in README/AGENTS in the same commit.
- Every new opcode gets a disasm entry and a test.
- Every new special form gets a permanent test and README coverage.
