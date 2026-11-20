# MITA Conditions (M4 first slice) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add VM `raise`/`guard`/`unwind_protect`, error values, and clean CLI recovery.

**Architecture:** `raise` stores a MITA `Value` in a thread-local slot and panics with a `MitaRaise` marker. `guard`/`unwind_protect` catch panics at the VM boundary by temporarily swapping out the caller's frame stack, running thunks to completion, restoring caller frames/registers/stack, and invoking a handler or cleanup.

**Tech Stack:** Rust 2021, register VM, `catch_unwind`, thread-local error slot, `cargo test`.

**Spec:** `docs/superpowers/specs/2026-11-20-conditions-design.md`

## Global Constraints

- Conditions are VM-only; tree and native behavior unchanged.
- `guard` syntax is `(guard handler body)`; handler is a one-argument closure.
- `unwind_protect` syntax is `(unwind_protect body cleanup)`; both are thunks.
- `raise` accepts exactly one MITA value.
- Builtin panics become string error values for the first slice; do not convert all builtins to `Result`.
- Errors do not roll back globals, sockets, files, or other side effects.
- Every new feature gets a permanent test in `tests/condition_test.rs`.
- No new crate dependencies.
- Keep M1/M2/M3 tests unchanged.

## Review Focus

- Caller registers/locals survive a guard (frame/reg/stack restoration).
- Handler closures capture lexical locals and receive the value unchanged.
- Nested guards and handler raises propagate correctly.
- `unwind_protect` runs cleanup on success and failure; cleanup errors override.
- The raise slot is not lost when cleanup succeeds, and is overwritten when cleanup raises.
- CLI catches `mita::Error`, `MitaRaise`, `&str`, and `String` panics, prints a clean line, resets VM frames/regs/stack, and continues the REPL.
- Internal unexpected panic payloads still re-panic.
- No regression in macro/tree/native tests.

---

### Task 1: Permanent condition tests (RED)

**Files:**
- Create: `tests/condition_test.rs`

**Interfaces:**
- Consumes: `Parser`, `Expr`, `Compiler`, `VM`, `register_all`.
- Produces: test helpers `parse_all`, `new_vm`, `run_exprs`, `eval_vm`, `eval_vm_result`.

- [x] **Step 1: Write helpers and the first tests**

Use the `tests/binding_test.rs` helper pattern. Add tests covering:

```rust
#[test]
fn guard_returns_body_value_on_success() {
    assert_eq!(eval_vm("(guard (muhe (e) 99) 42)"), "42");
}

#[test]
fn guard_catches_raise_value() {
    assert_eq!(eval_vm("(guard (muhe (e) e) (raise 42))"), "42");
}

#[test]
fn guard_catches_builtin_error() {
    assert_eq!(eval_vm("(guard (muhe (e) 99) (gusha unu 0))"), "99");
}

#[test]
fn guard_handler_captures_locals() {
    assert_eq!(
        eval_vm("(zido ((n 10)) (guard (muhe (e) (celi e n)) (raise 5)))"),
        "15"
    );
}

#[test]
fn guard_preserves_caller_locals() {
    assert_eq!(
        eval_vm("(zido ((n 7)) (in (guard (muhe (e) 0) (raise 1)) n))"),
        "7"
    );
}

#[test]
fn nested_guards_work() {
    let src = "(guard (muhe (e) (celi e 1)) \
               (guard (muhe (e) (raise e)) (raise 41)))";
    assert_eq!(eval_vm(src), "42");
}

#[test]
fn unwind_protect_runs_cleanup_on_success() {
    let src = "(movo n 0) \
               (zido ((r (unwind_protect 42 (movo n 1)))) (celi r n))";
    assert_eq!(eval_vm(src), "43");
}

#[test]
fn unwind_protect_runs_cleanup_on_error() {
    let src = "(movo n 0) \
               (guard (muhe (e) n) (unwind_protect (raise 5) (movo n 7)))";
    assert_eq!(eval_vm(src), "7");
}

#[test]
fn cleanup_error_overrides_body_error() {
    let src = "(guard (muhe (e) e) (unwind_protect (raise 5) (raise 9)))";
    assert_eq!(eval_vm(src), "9");
}
```

Run: `cargo test --test condition_test` → FAIL with `undefined variable: guard` / `raise`.

- [x] **Step 2: Do not implement yet**

Stop after confirming RED.

---

### Task 2: Error module, opcodes, compiler, and VM execution (GREEN)

**Files:**
- Create: `src/vm/error.rs`
- Modify: `src/vm/mod.rs`
- Modify: `src/vm/isa.rs`
- Modify: `src/compiler/mod.rs`
- Modify: `src/vm/exec.rs`

**Interfaces:**
- Consumes: `Value`, `Closure`, `catch_unwind`, `RefCell`.
- Produces:
  - `pub struct MitaRaise;`
  - `pub fn raise_value(value: Value) -> !`
  - `pub fn take_raise_value() -> Option<Value>`
  - `pub fn clear_raise_value()`
  - `OP_RAISE: u8 = 0x23`, `OP_GUARD: u8 = 0x24`, `OP_UNWIND_PROTECT: u8 = 0x25`.
  - `Compiler::compile_thunk`, `compile_guard`, `compile_unwind_protect`, `compile_raise`.
  - `VM::run_guarded`, `VM::run_unwind_protect`, `VM::reset_after_error`.

- [x] **Step 1: Add the error module**

`src/vm/error.rs`:

```rust
use std::cell::RefCell;
use crate::vm::value::Value;

thread_local! {
    static RAISE_VALUE: RefCell<Option<Value>> = RefCell::new(None);
}

pub struct MitaRaise;

pub fn raise_value(value: Value) -> ! {
    RAISE_VALUE.with(|slot| *slot.borrow_mut() = Some(value));
    std::panic::panic_any(MitaRaise)
}

pub fn take_raise_value() -> Option<Value> {
    RAISE_VALUE.with(|slot| slot.borrow_mut().take())
}

pub fn clear_raise_value() {
    RAISE_VALUE.with(|slot| *slot.borrow_mut() = None);
}
```

Add `pub mod error;` to `src/vm/mod.rs`.

- [x] **Step 2: Add opcodes**

`OP_RAISE`, `OP_GUARD`, `OP_UNWIND_PROTECT` in `isa.rs`, plus disasm:
- `RAISE x<rs>`
- `GUARD x<rd>, x<handler>, x<body>`
- `UNWIND-PROTECT x<rd>, x<body>, x<cleanup>`

- [x] **Step 3: Compiler special forms**

Add `raise`, `guard`, `unwind_protect` to `is_reserved_form` and the `compile_expr` match.

Add helpers:

```rust
fn make_thunk(body: Rc<Expr>) -> Rc<Expr> {
    upa(
        tiga_expr(make_tiga("muhe")),
        upa(Rc::new(Expr::Nil), upa(body, Rc::new(Expr::Nil))),
    )
}

fn compile_thunk(&mut self, name: &str, body: Rc<Expr>) -> u8 {
    // compile_lambda + const closure template + MAKE_CLOSURE
}
```

`compile_guard(kucha)`:
- parse exactly two forms: handler, body;
- compile handler with `compile_expr(handler, false)`;
- `body_reg = compile_thunk("guard_body", body)`;
- `emit_guard(result, handler_reg, body_reg)`.

`compile_unwind_protect(kucha)`:
- parse exactly two forms: body, cleanup;
- compile both as thunks;
- `emit_unwind_protect(result, body_reg, cleanup_reg)`.

`compile_raise(kucha)`:
- parse exactly one form;
- compile it;
- `emit_raise(reg)`;
- return `X0`.

- [x] **Step 4: VM opcode execution**

`exec.rs`:

```rust
OP_RAISE => {
    let val = self.reg(decode_rs1(inst)).clone();
    crate::vm::error::raise_value(val);
}
OP_GUARD => {
    let handler = self.reg(decode_rs1(inst)).clone();
    let body = self.reg(decode_rs2(inst)).clone();
    let result = self.run_guarded(handler, body);
    self.set_reg(decode_rd(inst), result);
}
OP_UNWIND_PROTECT => {
    let body = self.reg(decode_rs1(inst)).clone();
    let cleanup = self.reg(decode_rs2(inst)).clone();
    let result = self.run_unwind_protect(body, cleanup);
    self.set_reg(decode_rd(inst), result);
}
```

Implement `run_guarded`:
1. Validate both values are `Value::Closure`.
2. `let caller_frames = std::mem::take(&mut self.frames);`
3. Save `regs` and `stack`.
4. `clear_raise_value()`.
5. `catch_unwind(AssertUnwindSafe(|| self.run(body_closure)))`.
6. Clear frames; restore caller frames/regs/stack.
7. On success return body value.
8. On error: `err = take_raise_value().unwrap_or_else(|| payload_to_value(payload))`; run handler in an isolated frame stack (same swap pattern) with `run_with_args(handler, &[err])`; restore caller state; return handler result; if handler panics, restore and resume.

Implement `run_unwind_protect`:
1. Validate closures.
2. Save caller state; run body in isolated frames with catch.
3. Restore caller state; run cleanup in isolated frames with catch.
4. Restore caller state.
5. If cleanup panicked, resume cleanup payload.
6. If body panicked, resume body payload; else return body value.
7. Do not clear the raise slot between body and cleanup, so a successful cleanup preserves the original raise value.

`payload_to_value`:
- `mita::Error` → `Value::String`.
- `&str`/`String` → `Value::String`.
- else → `Value::String("panic")`.

- [x] **Step 5: Run condition tests**

Run: `cargo test --test condition_test -- --nocapture` → PASS.

- [x] **Step 6: Run full suite**

Run: `cargo test` → PASS.

---

### Task 3: CLI recovery (GREEN)

**Files:**
- Modify: `src/main.rs`

**Interfaces:**
- Consumes: `MitaRaise`, `take_raise_value`, `VM::reset_after_error`.
- Produces: clean error lines; REPL continues after `mita::Error`, `MitaRaise`, `&str`, `String`.

- [x] **Step 1: Add `reset_after_error` to VM**

```rust
pub fn reset_after_error(&mut self) {
    self.frames.clear();
    self.stack.clear();
    self.regs = std::array::from_fn(|_| Value::Nil);
}
```

- [x] **Step 2: Handle errors in main**

In the REPL `catch_unwind` error arm:
- `mita::Error` → print `err.0`; `vm.reset_after_error()`.
- `MitaRaise` → `take_raise_value()`; print value or `uncaught raise`; reset.
- `&str` / `String` → print; reset.
- EOF → break.
- other → `panic_any(e)`.

- [x] **Step 3: Manual REPL probe**

Feed two lines:

```text
(gusha unu 0)
(celi 1 2)
```

Expect an error line, then `3`, exit 0. Add a subprocess test only if practical; manual probe is acceptable for this slice.

- [x] **Step 4: Run full suite**

Run: `cargo test` → PASS.

---

### Task 4: Documentation and final regression

**Files:**
- Modify: `README.md`
- Modify: `AGENTS.md`
- No changes to `src/backend/mlir.rs` or `src/eval.rs`

- [x] **Step 1: Document conditions**

README section:
- `(raise value)`
- `(guard handler body)`
- `(unwind_protect body cleanup)`
- VM-only; errors from builtins become strings; no rollback; no stack traces yet.
- CLI prints runtime errors and continues.

AGENTS:
- VM opcodes `RAISE`, `GUARD`, `UNWIND-PROTECT`.
- Error module thread-local slot; frame-stack swap for isolated thunk execution.
- M4 first-slice limitations.

- [x] **Step 2: Full suite and manual checks**

```bash
cargo test
printf '%s\n' '(guard (muhe (e) 99) (gusha unu 0))' | ./target/debug/mita -doprompt 0
printf '%s\n' '(guard (muhe (e) e) (raise 42))' | ./target/debug/mita -doprompt 0
printf '%s\n' '(movo n 0) (in (unwind_protect 42 (movo n 1)) n)' | ./target/debug/mita -doprompt 0
```

Expected: `99`, `42`, `1`.

- [x] **Step 3: Final review**

Fresh reviewer or self-review against this plan/spec; fix Critical/Important with RED→GREEN tests. Do not commit unless requested.

---

## Execution record (2026-11-20)

- Completed all tasks; `cargo test` 259 passed / 0 failed.
- `tests/condition_test.rs` has 38 permanent tests, including CLI subprocess
  recovery checks.
- `unwind-protect` and `unwind_protect` are both accepted; the hyphenated form
  became available after reader hardening.
- The signal helper from `sys.mita` was renamed `raise_signal` to avoid
  colliding with the new condition form `raise`; VM and native syscall tests and
  docs were updated.
- Follow-up: preserve the original raise value across `unwind_protect` cleanup, even when cleanup runs a guard.

- Review fixes:
  - `compile_thunk` carries `top_level_origin` separately from `is_toplevel`;
  - panic suppression is scoped to the catch boundary, so panics outside it are
    still visible;
  - `reset_after_error` clears the raise slot;
  - `-doprompt 0` is parsed as false, and CLI tests assert no prompt;
  - stale signal-helper docs and special-form docs were corrected.
- R1a/R1b: tokens carry `line`/`col`, parser errors include positions, VM stack
  traces include function names and call-site `line:col`.

- R1d: core runtime errors are `RuntimeError` values delivered as `(error kind "message")`; guard rethrows internal Rust panics.
