# MITA Lexical Closures (M2) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make VM lambdas capture lexical locals so returned/nested/stored closures work, with a permanent test for every new behavior.

**Architecture:** Keep the register VM and the existing `Closure.upvalues: Vec<Rc<RefCell<Value>>>`. Add per-function `UpvalueDesc` metadata, a compiler capture environment, `OP_MAKE_CLOSURE`/`OP_GETUPVAL`, and snapshot capture at closure creation. Globals stay on `GETGLOBAL`/`SETGLOBAL`; captured locals are copied into cells. No mutable upvalues in this milestone.

**Tech Stack:** Rust 2021, register VM, `cargo test`.

**Spec:** `docs/superpowers/specs/2026-11-20-lexical-closures-design.md`

## Global Constraints

- Capturing closures are VM-only. Tree and native behavior is unchanged: native still rejects captures with `lambda captures outer variable`.
- Capture is by value snapshot. Do not implement mutable upvalues / `SETUPVAL` in M2.
- `movo` on a captured variable is a compile-time error: `movo: cannot assign captured variable <name>`.
- Globals are not upvalues: `movo`-defined globals and `sada` functions continue to use `GETGLOBAL`/`SETGLOBAL`.
- Every new feature gets a permanent test in `tests/closure_test.rs`; do not delete or weaken these tests later without a spec change.
- No new crate dependencies.
- The working tree has pre-existing uncommitted work. Do not revert it and do not commit unrelated files. No commits are planned unless the user asks.
- Keep M1 `nil`/`nye`, global binding, and arity semantics unchanged.

## Review Focus

- Grandparent capture: `(muhe (a) (muhe (b) (muhe (c) a)))` must forward `a` through the middle lambda even though the middle body never mentions it.
- Shadowing: a closure must capture the binding visible at creation, and the outer binding must be restored after the inner `zido` exits.
- Snapshot: an outer `movo` after closure creation must not change what the closure sees; this is intentional and tested.
- `movo` on a captured variable must fail at compile time, not silently become a global update.
- Tail calls to capturing closures must work (higher-order `apply1` test).
- Variadic rest parameters must be capturable.
- Global storage of a closure (`movo add2 (make_adder 2)`) must call through `OP_CALL`'s global path.
- M1 binding tests and native non-capturing lambda tests must keep passing.

---

### Task 1: Permanent closure tests (RED)

**Files:**
- Create: `tests/closure_test.rs`

**Interfaces:**
- Consumes: `mita::{Parser, Expr}`, `mita::compiler::Compiler`, `mita::vm::{VM, builtins::register_all, value::Closure}`.
- Produces: test helpers `parse_all`, `new_vm`, `run_exprs`, `eval_vm`, `eval_vm_result`, `eval_vm_lines`, used by all closure tests.

- [x] **Step 1: Write the test helpers**

Copy the helper pattern from `tests/binding_test.rs`:

```rust
fn parse_all(source: &str) -> Vec<Rc<Expr>> { /* skip_space + parser.list loop */ }
fn new_vm() -> VM { /* VM::new + register_all */ }
fn run_exprs(vm: &mut VM, exprs: &[Rc<Expr>]) -> String { /* compile_toplevel + define globals + run */ }
fn eval_vm(source: &str) -> String { /* new_vm + parse_all + run_exprs */ }
fn eval_vm_result(source: &str) -> Result<String, String> { /* catch_unwind + downcast Error/&str/String */ }
fn eval_vm_lines(lines: &[&str]) -> Vec<String> { /* one persistent VM, one compile per line */ }
```

- [x] **Step 2: Add the 15 permanent tests**

Add these tests with the exact expected values:

| # | Test name | Source | Expected |
|---|---|---|---|
| 1 | `returns_a_closure_that_captures_a_parameter` | `(sada ((make_adder (muhe (n) (muhe (x) (celi x n)))))) ((make_adder 2) 3)` | `5` |
| 2 | `independent_closures_capture_independent_values` | `(sada ((make_adder (muhe (n) (muhe (x) (celi x n)))))) (zido ((add1 (make_adder 1)) (add2 (make_adder 2))) (celi (add1 10) (add2 10)))` | `23` |
| 3 | `captures_a_zido_binding` | `(zido ((n 10)) ((muhe (x) (celi x n)) 5))` | `15` |
| 4 | `captures_multiple_locals` | `(zido ((a 1) (b 2)) ((muhe () (celi a b))))` | `3` |
| 5 | `nested_closures_capture_grandparent` | `(sada ((outer (muhe (a) (muhe (b) (muhe (c) (celi (celi a b) c))))))) (((outer 1) 2) 3)` | `6` |
| 6 | `passes_capturing_closure_to_higher_order_function` | `(sada ((apply1 (muhe (f x) (f x))))) (zido ((n 10)) (apply1 (muhe (y) (celi y n)) 5))` | `15` |
| 7 | `captures_a_variadic_rest_parameter` | `(sada ((make (muhe args (muhe () args))))) ((make 1 2 3))` | `(1 2 3)` |
| 8 | `stores_a_closure_in_a_global` | `(sada ((make_adder (muhe (n) (muhe (x) (celi x n)))))) (movo add2 (make_adder 2)) (add2 5)` | `7` |
| 9 | `same_closure_can_be_called_multiple_times` | `(sada ((make_adder (muhe (n) (muhe (x) (celi x n)))))) (zido ((add5 (make_adder 5))) (celi (add5 1) (add5 2)))` | `13` |
| 10 | `shadowed_binding_is_captured_at_creation` | `(zido ((n 1)) (in (zido ((n 2)) (movo saved (muhe () n))) (celi (saved) n)))` | `3` |
| 11 | `snapshot_capture_does_not_observe_later_movo` | `(zido ((n 1)) (in (zido ((f (muhe () n))) (in (movo n 2) (f)))))` | `1` |
| 12 | `movo_on_captured_variable_is_rejected` | `(sada ((f (muhe (n) (muhe () (movo n 2)))))) ((f 1))` | error containing `cannot assign captured variable` |
| 13 | `non_capturing_lambda_still_works` | `(sada ((twice (muhe (x) (celi x x))))) (twice 5)` | `10` |
| 14 | `closure_created_in_conditional_branch` | `(sada ((choose (muhe (n) (ka da (muhe () n) (muhe () 0)))))) ((choose 7))` | `7` |
| 15 | `closure_survives_across_repl_lines` | lines: `(zido ((n 5)) (movo saved (muhe (x) (celi x n))))`, `(saved 7)` | second result `12` |

Use `eval_vm_result(...).expect_err(...)` and `err.contains("cannot assign captured variable")` for test 12. For test 15, assert only `results[1] == "12"`; the first line's printed closure format is not part of the contract.

- [x] **Step 3: Run the tests to verify they fail**

Run: `cargo test --test closure_test -- --nocapture`

Expected: all closure tests fail; the dominant VM error is `expect number, got n` or `undefined variable: n`. Test 12 may currently fail with `undefined variable: n` instead of the captured-variable message.

- [x] **Step 4: Do not implement yet**

Stop after confirming the RED state. Task 2 makes tests 1–11 and 13–15 pass; Task 3 makes test 12 pass.

---

### Task 2: Compiler capture metadata and VM closure execution (GREEN)

**Files:**
- Modify: `src/vm/value.rs:18-32`
- Modify: `src/vm/isa.rs:34-35, 186-210`
- Modify: `src/compiler/mod.rs:8-42, 80-142, 144-236, 323-350, 448-485, 695-735`
- Modify: `src/vm/exec.rs:1-5, 300-380, 437-470`

**Interfaces:**
- Consumes: `Value`, `Closure`, `FuncObject`, `Rc`, `RefCell`.
- Produces:
  - `pub enum UpvalueDesc { Local(u8), Upvalue(u16) }` in `src/vm/value.rs`.
  - `FuncObject.upvalues: Vec<UpvalueDesc>`.
  - `Compiler` fields `upvalues: Vec<UpvalueDesc>`, `upvalue_names: HashMap<String, u16>`, `capture_env: Option<CaptureEnv>`.
  - `Compiler::compile_lambda(&mut self, name: &str, lambda: Rc<Expr>) -> FuncObject`.
  - `Compiler::resolve_upvalue(&mut self, name: &str) -> Option<u16>`.
  - `Compiler::ensure_upvalue(&mut self, name: &str, source: UpvalueSource) -> u16`.
  - `Compiler::is_captured(&self, name: &str) -> bool` (used by Task 3).
  - `Compiler::emit_make_closure(&mut self, rd: u8, idx: u32)`.
  - `Compiler::emit_getupval(&mut self, rd: u8, idx: u32)`.
  - `OP_MAKE_CLOSURE: u8 = 0x21`, `OP_GETUPVAL: u8 = 0x22`.
  - VM behavior: `MAKE_CLOSURE` copies `Local(reg)` values into new `Rc<RefCell<Value>>` cells and clones `Upvalue(idx)` cells; `GETUPVAL` reads a captured value.

- [x] **Step 1: Add `UpvalueDesc` and `FuncObject.upvalues`**

In `src/vm/value.rs`:

```rust
#[derive(Clone, Copy, Debug)]
pub enum UpvalueDesc {
    Local(u8),
    Upvalue(u16),
}

pub struct FuncObject {
    // existing fields...
    pub upvalues: Vec<UpvalueDesc>,
}
```

Update the only `FuncObject` constructor in `Compiler::new` with `upvalues: Vec::new()`.

- [x] **Step 2: Add compiler capture state**

In `src/compiler/mod.rs`:

```rust
#[derive(Clone, Copy)]
enum UpvalueSource {
    Local(u8),
    Upvalue(u16),
}

struct CaptureEnv {
    bindings: HashMap<String, UpvalueSource>,
}

pub struct Compiler {
    // existing fields...
    upvalues: Vec<UpvalueDesc>,
    upvalue_names: HashMap<String, u16>,
    capture_env: Option<CaptureEnv>,
}
```

Initialize `upvalues`, `upvalue_names`, and `capture_env` in `Compiler::new`.

- [x] **Step 3: Make `compile_lambda` capture-aware**

Change `fn compile_lambda(name: &str, lambda: Rc<Expr>) -> FuncObject` to `fn compile_lambda(&mut self, name: &str, lambda: Rc<Expr>) -> FuncObject`.

Build the child's capture environment before compiling the body:

1. Insert every `self.locals` entry as `UpvalueSource::Local(reg)`.
2. Insert every `self.upvalue_names` entry as `UpvalueSource::Upvalue(idx)` only if the name is not already present.
3. For every binding in `self.capture_env` not already present, call `self.ensure_upvalue(name, source)` and insert the result as `UpvalueSource::Upvalue(parent_idx)`. This is the forwarding step for grandparent variables.
4. Set `compiler.capture_env = Some(CaptureEnv { bindings })`.

After compiling the body, set `compiler.func.upvalues = compiler.upvalues.clone()` next to `num_locals`/`used_regs`.

Update both call sites:
- `compile_muhe_into`: `let func_compiler = compiler.compile_lambda(&name, lambda);`
- `compile_expr` `"muhe"` arm: `let func = self.compile_lambda("lambda", expr);`

- [x] **Step 4: Resolve free atoms through upvalues**

In `Compiler::compile_expr` atom fallback, before the predefined/global branch:

```rust
if let Some(&idx) = self.upvalue_names.get(&text) {
    let reg = self.alloc_temp();
    self.emit_getupval(reg, idx as u32);
    reg
} else if let Some(idx) = self.resolve_upvalue(&text) {
    let reg = self.alloc_temp();
    self.emit_getupval(reg, idx as u32);
    reg
} else if let Some(val) = Self::predefined_value(&text) {
    // existing LI path
} else {
    // existing GETGLOBAL path
}
```

`resolve_upvalue` looks up `self.capture_env` and, on a hit, appends `UpvalueDesc::Local`/`Upvalue` to `self.upvalues`, records the index in `self.upvalue_names`, and returns the index.

- [x] **Step 5: Emit `MAKE_CLOSURE` instead of `LI` for lambdas**

Add `emit_make_closure`/`emit_getupval` helpers next to `emit_li`.

In `compile_muhe_into`, replace the `emit_li(target_reg, idx)` for a closure template with `emit_make_closure(target_reg, idx as u32)`. Keep the const-pool `Value::Closure` template and `DEFGLOBAL`.

In `compile_expr` `"muhe"`, replace `emit_li(reg, idx)` with `emit_make_closure(reg, idx as u32)`.

- [x] **Step 6: Add VM opcodes**

In `src/vm/isa.rs`:

```rust
pub const OP_MAKE_CLOSURE: u8 = 0x21;
pub const OP_GETUPVAL: u8 = 0x22;
```

Add `disasm` arms:
- `MAKE_CLOSURE x<rd>, <idx> ; <const>`
- `GETUPVAL x<rd>, <idx>`

- [x] **Step 7: Execute the opcodes**

In `src/vm/exec.rs`, import `std::cell::RefCell` and `UpvalueDesc`.

Add arms next to `OP_SETGLOBAL`:

```rust
OP_MAKE_CLOSURE => {
    let idx = decode_imm18(inst) as usize;
    let template = match &self.frame().closure.func.const_pool[idx] {
        Value::Closure(c) => c.clone(),
        _ => panic!("make_closure: expected closure template"),
    };
    let mut upvalues = Vec::with_capacity(template.func.upvalues.len());
    for desc in &template.func.upvalues {
        let cell = match desc {
            UpvalueDesc::Local(reg) => Rc::new(RefCell::new(self.reg(*reg).clone())),
            UpvalueDesc::Upvalue(i) => self.frame().closure.upvalues[*i as usize].clone(),
        };
        upvalues.push(cell);
    }
    let closure = Value::Closure(Rc::new(Closure {
        func: template.func.clone(),
        upvalues,
    }));
    self.set_reg(decode_rd(inst), closure);
}
OP_GETUPVAL => {
    let idx = decode_imm18(inst) as usize;
    let val = self.frame().closure.upvalues[idx].borrow().clone();
    self.set_reg(decode_rd(inst), val);
}
```

Ensure the `template` and any `self.frame()`/`self.reg()` borrows end before `self.set_reg` (clone the template and collect `upvalues` first).

- [x] **Step 8: Run the closure tests**

Run: `cargo test --test closure_test -- --nocapture`

Expected: 14/15 pass; only `movo_on_captured_variable_is_rejected` still fails because Task 3 has not added the compile-time rejection yet.

- [x] **Step 9: Run the full suite**

Run: `cargo test`

Expected: PASS for all existing tests and 14 new closure tests. If a test fails, fix the implementation, not the test's expected value.

---

### Task 3: Reject `movo` on captured variables (GREEN)

**Files:**
- Modify: `src/compiler/mod.rs:448-485`

**Interfaces:**
- Consumes: `Compiler::upvalue_names`, `Compiler::capture_env`.
- Produces: `Compiler::is_captured(&self, name: &str) -> bool`; `compile_setq` panic with `movo: cannot assign captured variable <name>`.

- [x] **Step 1: Add `is_captured`**

```rust
fn is_captured(&self, name: &str) -> bool {
    self.upvalue_names.contains_key(name)
        || self
            .capture_env
            .as_ref()
            .map_or(false, |env| env.bindings.contains_key(name))
}
```

- [x] **Step 2: Use it in `compile_setq`**

After the `self.locals.get(...)` branch and before the top-level/global branch:

```rust
} else if self.is_captured(&var_tok.text) {
    panic!("movo: cannot assign captured variable {}", var_tok.text);
} else {
    // existing DEFGLOBAL/SETGLOBAL branch
}
```

- [x] **Step 3: Run the failing-then-passing test**

Run: `cargo test --test closure_test movo_on_captured_variable_is_rejected -- --nocapture`

Expected: PASS, error contains `cannot assign captured variable`.

- [x] **Step 4: Run all closure tests**

Run: `cargo test --test closure_test -- --nocapture`

Expected: 15/15 pass.

- [x] **Step 5: Run the full suite**

Run: `cargo test`

Expected: PASS.

---

### Task 4: Documentation, native/tree isolation, and final regression

**Files:**
- Modify: `README.md` (closure semantics and `movo` restriction)
- Modify: `AGENTS.md` (closure model / upvalues)
- Modify: `src/vm/value.rs` only if a comment is needed
- No changes to `src/backend/mlir.rs` or `src/eval.rs`

**Interfaces:**
- Consumes: Tasks 1–3.
- Produces: user-facing documentation; no behavior changes.

- [x] **Step 1: Document VM closure semantics**

In `README.md`, add a short section after the built-in function list:

```markdown
### Closures (VM)

`muhe` captures the local bindings visible where it is created. Capturing is
currently by value: a closure sees the value at creation time, not later
`movo` changes. Capturing closures are a VM feature; the tree interpreter and
native backend do not support them yet.

```lisp
(sada ((make_adder (muhe (n) (muhe (x) (celi x n))))))
((make_adder 2) 3)   ; => 5
```

`movo` on a captured variable is rejected:
`movo: cannot assign captured variable n`.
```

- [x] **Step 2: Document the upvalue model in AGENTS.md**

Add a short note under VM/compiler conventions: `FuncObject.upvalues` describes
`Local(reg)`/`Upvalue(idx)` captures; `MAKE_CLOSURE` snapshots locals into
`Rc<RefCell<Value>>`; `GETUPVAL` reads them; mutable capture is deferred.

- [x] **Step 3: Verify native capture behavior is unchanged**

Run: `cargo test --test native_build`

Expected: PASS (18 tests) or skip if the native toolchain is unavailable. The
existing `lambda captures outer variable` error must remain.

- [x] **Step 4: Verify tree tests are unchanged**

Run: `cargo test --test eval_tests`

Expected: PASS. Do not add closure tests to the tree interpreter.

- [x] **Step 5: Run the full suite**

Run: `cargo test`

Expected: PASS. Manual probes:

```bash
printf '%s\n' '(sada ((make_adder (muhe (n) (muhe (x) (celi x n)))))) ((make_adder 2) 3)' | ./target/debug/mita -doprompt 0
printf '%s\n' '(sada ((outer (muhe (a) (muhe (b) (muhe (c) (celi (celi a b) c))))))) (((outer 1) 2) 3)' | ./target/debug/mita -doprompt 0
printf '%s\n' '(zido ((n 10)) ((muhe (x) (celi x n)) 5))' | ./target/debug/mita -doprompt 0
```

Expected: `5`, `6`, `15`.

- [x] **Step 6: Do not commit unrelated changes**

The working tree has pre-existing uncommitted work. Do not run `git add -A`
or `git commit -a`. If a commit is explicitly requested, stage only the M2
files: `src/vm/value.rs`, `src/vm/isa.rs`, `src/vm/exec.rs`,
`src/compiler/mod.rs`, `tests/closure_test.rs`, `README.md`, `AGENTS.md`,
and the M2 spec/plan. `src/compiler/mod.rs` and `README.md` also contain
pre-existing edits, so only commit with the owner's confirmation.

---

## Execution record (2026-11-20)

- Completed all tasks; `cargo test` 156 passed / 0 failed.
- `tests/closure_test.rs` grew from the planned 15 tests to 23 permanent tests, adding:
  captured function calls (tail/non-tail), captured function shadowing a builtin,
  grandparent `movo` rejection, global updates/reads from closures, lexical-vs-global
  precedence, and capture of function locals after the function returns.
- Review found and fixed `compile_call` resolving only locals/builtins/globals; it now
  resolves upvalues and the parent capture environment before builtins/globals.
- Added `native_rejects_capturing_lambda` and fixed native test tool discovery to look
  under `/usr/lib/llvm-*/bin` in addition to `PATH`.

- R2 complete: all named locals are cells (`LOADCELL`/`STORECELL`), cells are shared by defining frame and sibling/nested closures; `SETUPVAL` mutates captured cells.
