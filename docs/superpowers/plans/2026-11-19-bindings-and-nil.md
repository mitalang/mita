# MITA Binding Semantics and Nil Consistency (M1) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add global value bindings to the VM, unify `nil`/`nya`/`nye`/`'()` semantics across tree/VM/native, and enforce fixed-arity lambda calls.

**Architecture:** Keep the existing register VM. Add `GETGLOBAL`/`DEFGLOBAL` opcodes next to the existing `SETGLOBAL`; make `movo` emit the right opcode based on whether the target is local, a top-level definition, or an existing global. Free atom references compile to `GETGLOBAL` instead of a symbol constant. Nil/false equality is fixed in the VM, tree reference tests, and the native C runtime.

**Tech Stack:** Rust 2021, `cargo test`, register VM, MLIR/LLVM native backend (only a small C runtime equality change in this milestone).

**Spec:** `docs/superpowers/specs/2026-11-19-bindings-and-nil-design.md`

## Global Constraints

- Do not introduce a new surface keyword. Reuse `movo` and `sada`.
- `nil` = `nya` = `'()` = `Value::Nil`; `nye` = `Value::Bool(false)` and must not equal `'()`.
- Truthiness stays `da`-only.
- Global reads must panic with `undefined variable: <name>`; they must not return a symbol.
- Function-level `movo` may only update an existing global; it must not create one.
- Native backend gets only the nil/false equality fix; do not add native globals in this milestone.
- The working tree already has uncommitted user changes. Do not revert them and do not commit unrelated files. Stage only this milestone's new files if a commit is requested; otherwise leave changes uncommitted.
- No new crate dependencies.

## Review Focus

- `(shato nye '())` must be `nye`, while `(shato '() nil)` must be `da` in both tree and VM.
- Reading a misspelled name inside a function must fail loudly, not print the symbol or return nil.
- A top-level `movo` must survive into later REPL lines and later files.
- A function that mutates a global must observe earlier global state and later calls must observe the mutation.
- Arity mismatch must fail before the callee body runs; variadic lambdas must still accept any argument count.
- Existing `sada` recursion, `zido` shadowing, and native non-capturing lambda tests must keep passing.

---

### Task 1: Nil/false semantics tests (RED)

**Files:**
- Create: `tests/binding_test.rs`

**Interfaces:**
- Consumes: `mita::{Context, Expr, Parser}`, `mita::compiler::Compiler`, `mita::vm::VM`, `mita::vm::builtins::register_all`.
- Produces: `parse_all(&str) -> Vec<Rc<Expr>>`, `eval_tree(&str) -> String`, `eval_vm(&str) -> String`, `eval_vm_result(&str) -> Result<String, String>`, `eval_vm_lines(&[&str]) -> Vec<String>` test helpers used by later tasks.

- [x] **Step 1: Write the failing nil/false tests**

Create `tests/binding_test.rs` with the helpers from `tests/statements_test.rs` plus these tests:

```rust
#[test]
fn nil_nya_and_empty_list_are_the_same_value() {
    for source in ["(shato '() nil)", "(shato '() nya)", "(shato nil nya)"] {
        assert_eq!(eval_tree(source), "da", "tree: {source}");
        assert_eq!(eval_vm(source), "da", "vm: {source}");
    }
}

#[test]
fn nye_is_not_the_empty_list() {
    for source in ["(shato nye '())", "(shato nye nil)", "(shato nye nya)"] {
        assert_eq!(eval_tree(source), "nye", "tree: {source}");
        assert_eq!(eval_vm(source), "nye", "vm: {source}");
    }
}
```

- [x] **Step 2: Run the tests to verify they fail**

Run: `cargo test --test binding_test nil_nya_and_empty_list_are_the_same_value nye_is_not_the_empty_list -- --nocapture`

Expected: FAIL. At least `(shato '() nil)` is `nye` in the VM today, and `(shato nye '())` is `da` in the VM today.

- [x] **Step 3: Do not implement yet**

Stop after confirming the RED state. Task 2 makes these pass.

---

### Task 2: Nil/false semantics implementation (GREEN)

**Files:**
- Modify: `src/compiler/mod.rs:627-639`
- Modify: `src/vm/builtins.rs:358-369`
- Modify: `src/vm/exec.rs:492-503`
- Modify: `runtime/mita_runtime.c:137-165`

**Interfaces:**
- Consumes: `Value::Nil`, `Value::Bool(false)`.
- Produces: `predefined_value("nil") -> Some(Value::Nil)`; `values_eq`/`values_equal`/`mita_equal` treat nil and false as distinct.

- [x] **Step 1: Add `nil` to VM predefined values**

In `Compiler::predefined_value`, add:

```rust
"nil" => Some(Value::Nil),
```

Place it next to `"nya"`.

- [x] **Step 2: Stop conflating nil and false in the VM**

In `src/vm/builtins.rs` `values_eq` and `src/vm/exec.rs` `values_equal`, replace:

```rust
(Nil, Nil) | (Nil, Bool(false)) | (Bool(false), Nil) => true,
```

with:

```rust
(Nil, Nil) => true,
```

- [x] **Step 3: Stop conflating nil and false in the native runtime**

In `runtime/mita_runtime.c`, delete the two special cases in `mita_equal` that return 1 for `MITA_TAG_NIL` vs `MITA_TAG_BOOL` with payload 0. The remaining tag switch already makes nil equal only to nil.

- [x] **Step 4: Run the nil tests**

Run: `cargo test --test binding_test nil_nya_and_empty_list_are_the_same_value nye_is_not_the_empty_list -- --nocapture`

Expected: PASS for both tests.

- [x] **Step 5: Run the existing test suite**

Run: `cargo test`

Expected: PASS. If an existing test depends on the old `nye == '()` behavior, update that test to the new semantics from the spec.

---

### Task 3: Global binding tests (RED)

**Files:**
- Modify: `tests/binding_test.rs`

**Interfaces:**
- Consumes: the helpers from Task 1; `eval_vm_lines` compiles each line separately against one persistent `VM`, matching `src/main.rs`.
- Produces: tests for top-level definition, function reads, function writes, REPL persistence, and unbound-variable errors.

- [x] **Step 1: Add the failing global tests**

Append to `tests/binding_test.rs`:

```rust
#[test]
fn top_level_movo_defines_a_global() {
    assert_eq!(eval_vm("(movo counter 42) counter"), "42");
    assert_eq!(eval_tree("(movo counter 42) counter"), "42");
}

#[test]
fn function_reads_a_global() {
    let source = "(movo counter 42) \
                  (sada ((get_counter (muhe () counter)))) \
                  (get_counter)";
    assert_eq!(eval_vm(source), "42");
}

#[test]
fn function_updates_an_existing_global() {
    let source = "(movo counter 1) \
                  (sada ((inc_counter (muhe () (movo counter (celi counter unu)))))) \
                  (inc_counter) \
                  (inc_counter) \
                  counter";
    assert_eq!(eval_vm(source), "3");
}

#[test]
fn globals_persist_across_repl_lines() {
    let results = eval_vm_lines(&["(movo answer 41)", "(movo answer (celi answer unu))", "answer"]);
    assert_eq!(results, vec!["41".to_string(), "42".to_string(), "42".to_string()]);
}

#[test]
fn unbound_global_read_fails_loudly() {
    let err = eval_vm_result("no_such_variable").expect_err("expected undefined-variable error");
    assert!(err.contains("undefined variable"), "unexpected error: {err}");
}

#[test]
fn function_level_movo_does_not_create_a_global() {
    let source = "(sada ((bad (muhe () (movo typo 1)))) (bad)";
    assert!(eval_vm_result(source).is_err(), "movo must not create a missing global");
}
```

- [x] **Step 2: Run the tests to verify they fail**

Run: `cargo test --test binding_test top_level_movo_defines_a_global function_reads_a_global function_updates_an_existing_global globals_persist_across_repl_lines unbound_global_read_fails_loudly function_level_movo_does_not_create_a_global -- --nocapture`

Expected: FAIL. `movo` currently panics with `movo: undefined variable counter`; unbound reads currently return a symbol instead of panicking.

- [x] **Step 3: Do not implement yet**

Stop after confirming the RED state. Task 4 makes these pass.

---

### Task 4: Global binding implementation (GREEN)

**Files:**
- Modify: `src/vm/isa.rs:34-35, 186-197`
- Modify: `src/compiler/mod.rs:80-107, 144-179, 448-471, 565-625, 695-710`
- Modify: `src/vm/exec.rs:437-445`

**Interfaces:**
- Consumes: `encode_u`, `decode_imm18`, `decode_rd`, `Value::Symbol`.
- Produces:
  - `OP_GETGLOBAL: u8 = 0x1F`, `OP_DEFGLOBAL: u8 = 0x20`.
  - `Compiler::emit_getglobal(&mut self, rd: u8, name_idx: u32)`.
  - `Compiler::emit_defglobal(&mut self, rd: u8, name_idx: u32)`.
  - `Compiler::emit_setglobal(&mut self, rd: u8, name_idx: u32)`.
  - VM behavior: `GETGLOBAL` panics on missing name; `DEFGLOBAL` inserts or overwrites; `SETGLOBAL` updates only an existing name.

- [x] **Step 1: Add the opcodes**

In `src/vm/isa.rs`, add:

```rust
pub const OP_GETGLOBAL: u8 = 0x1F;
pub const OP_DEFGLOBAL: u8 = 0x20;
```

Extend `disasm` with `GETGLOBAL` and `DEFGLOBAL` cases mirroring the existing `SETGLOBAL` formatting.

- [x] **Step 2: Compile atom reads through `GETGLOBAL`**

In `Compiler::compile_expr`, the atom fallback currently does:

```rust
let val = Self::predefined_value(&text)
    .unwrap_or_else(|| Value::Symbol(text.into()));
let idx = self.add_const(val);
self.emit_li(reg, idx as u32);
```

Replace it with:

```rust
if let Some(val) = Self::predefined_value(&text) {
    let idx = self.add_const(val);
    self.emit_li(reg, idx as u32);
} else {
    let name_idx = self.add_const(Value::Symbol(text.into()));
    self.emit_getglobal(reg, name_idx as u32);
}
```

Keep the local-register fast path before this branch unchanged.

- [x] **Step 3: Compile `movo` into local / define / update**

In `Compiler::compile_setq`, for each assignment:

- If `self.locals.get(&var_tok.text)` is `Some(reg)`: keep `emit_mv(reg, val)` and set `result = reg`.
- Else if `self.is_toplevel`: emit `DEFGLOBAL` with the value register and set `result = val`.
- Else: emit `SETGLOBAL` with the value register and set `result = val`.

Add the three `emit_*global` helpers next to `emit_li`; all use `encode_u(OP_..., rd, name_idx)`.

- [x] **Step 4: Use `DEFGLOBAL` for top-level `sada` and remove the X3 alias**

In `Compiler::compile_muhe_into`:

- Replace `encode_u(OP_SETGLOBAL, ...)` with `encode_u(OP_DEFGLOBAL, ...)`.
- Remove the `compiler.locals.retain(...)` and `compiler.locals.insert(name.clone(), target_reg)` pair. The function name must be resolved through the global table for both calls and value references.
- Keep `globals.insert(name, Value::Nil)` so the existing test harness and `main.rs` can predefine the name; `DEFGLOBAL` overwrites it at runtime.

- [x] **Step 5: Execute the new opcodes**

In `src/vm/exec.rs`, next to `OP_SETGLOBAL`:

- `GETGLOBAL`: read the name from `self.frame().closure.func.const_pool[idx]`, look it up in `self.globals`, and panic with `undefined variable: <name>` if missing.
- `DEFGLOBAL`: insert the value into `self.globals`, overwriting if present.
- `SETGLOBAL`: if the name is missing, panic with `undefined variable: <name>`; otherwise insert the value.

- [x] **Step 6: Run the global tests**

Run: `cargo test --test binding_test top_level_movo_defines_a_global function_reads_a_global function_updates_an_existing_global globals_persist_across_repl_lines unbound_global_read_fails_loudly function_level_movo_does_not_create_a_global -- --nocapture`

Expected: PASS for all six tests.

- [x] **Step 7: Run the full test suite**

Run: `cargo test`

Expected: PASS. Pay special attention to `statements_test` recursion/shadowing tests after removing the top-level X3 alias.

---

### Task 5: Arity tests (RED)

**Files:**
- Modify: `tests/binding_test.rs`

**Interfaces:**
- Consumes: `eval_vm_result` from Task 1.
- Produces: tests for too-few, too-many, and variadic calls.

- [x] **Step 1: Add the failing arity tests**

Append to `tests/binding_test.rs`:

```rust
#[test]
fn fixed_arity_rejects_too_few_arguments() {
    let source = "(sada ((f (muhe (x y) (celi x y))))) (f 1)";
    let err = eval_vm_result(source).expect_err("expected arity error");
    assert!(err.contains("arity mismatch"), "unexpected error: {err}");
}

#[test]
fn fixed_arity_rejects_too_many_arguments() {
    let source = "(sada ((f (muhe (x y) (celi x y))))) (f 1 2 3)";
    let err = eval_vm_result(source).expect_err("expected arity error");
    assert!(err.contains("arity mismatch"), "unexpected error: {err}");
}

#[test]
fn variadic_lambda_still_accepts_any_count() {
    let source = "(sada ((v (muhe args args)))) (v 1 2 3)";
    assert_eq!(eval_vm(source), "(1 2 3)");
}
```

- [x] **Step 2: Run the tests to verify they fail**

Run: `cargo test --test binding_test fixed_arity_rejects_too_few_arguments fixed_arity_rejects_too_many_arguments variadic_lambda_still_accepts_any_count -- --nocapture`

Expected: FAIL. The VM currently returns `1` for `(f 1)`, `3` for `(f 1 2 3)`, and the variadic test already passes.

- [x] **Step 3: Do not implement yet**

Stop after confirming the RED state. Task 6 makes the arity tests pass.

---

### Task 6: Arity implementation (GREEN)

**Files:**
- Modify: `src/vm/exec.rs:465-488, 300-390`

**Interfaces:**
- Consumes: `Rc<Closure>`, `Closure.func.num_params`, `Closure.func.variadic`.
- Produces: `fn check_arity(closure: &Closure, argc: usize)`.

- [x] **Step 1: Add the arity helper**

In `src/vm/exec.rs`, add:

```rust
fn check_arity(closure: &Closure, argc: usize) {
    if !closure.func.variadic && argc != closure.func.num_params as usize {
        panic!(
            "arity mismatch: {} expected {} args, got {}",
            closure.func.name, closure.func.num_params, argc
        );
    }
}
```

- [x] **Step 2: Check arity on normal calls**

At the start of `enter_closure`, before the variadic argument-list construction, call `check_arity(&closure, argc)`.

- [x] **Step 3: Check arity on tail calls**

In both Closure-returning branches of `OP_TAIL` — the direct `Value::Closure` case and the `Value::Symbol` → global `Value::Closure` case — call `check_arity(&closure, argc)` before modifying the frame or building a variadic list.

- [x] **Step 4: Run the arity tests**

Run: `cargo test --test binding_test fixed_arity_rejects_too_few_arguments fixed_arity_rejects_too_many_arguments variadic_lambda_still_accepts_any_count -- --nocapture`

Expected: PASS for all three tests.

- [x] **Step 5: Run the full test suite**

Run: `cargo test`

Expected: PASS.

---

### Task 7: Documentation, manual verification, and regression

**Files:**
- Modify: `README.md` (pre-defined variables section)
- Modify: `docs/hilichurlian-naming.md` only if it claims a different nil/false model
- Modify: `tests/binding_test.rs` only for helper cleanup, if needed

**Interfaces:**
- Consumes: all previous tasks.
- Produces: user-facing documentation of `nil`/`nya`/`nye` and global `movo`.

- [x] **Step 1: Document the value model**

In `README.md` under “Pre-defined variables”, add:

```markdown
* `nil` / `nya` / `'()` empty list / nil value (all the same value)
* `nye` false; distinct from the empty list
```

Keep `nya` listed as nil and `nye` listed as false; do not describe `nye` as `nil`.

- [x] **Step 2: Document global `movo`**

In the `movo` section (or the built-in function list), add one sentence:

```markdown
`(movo name value)` at top level defines a global; inside a function it updates an existing global and errors if the name is unbound.
```

- [x] **Step 3: Run the full suite one more time**

Run: `cargo test`

Expected: PASS.

- [x] **Step 4: Run manual CLI probes**

Build: `cargo build`

Run each line through the CLI with prompts disabled:

```bash
printf '%s\n' '(movo counter 42) counter' | ./target/debug/mita -doprompt 0
printf '%s\n' "(shato '() nil)" | ./target/debug/mita -doprompt 0
printf '%s\n' "(shato nye '())" | ./target/debug/mita -doprompt 0
printf '%s\n' '(movo counter 1) (sada ((inc (muhe () (movo counter (celi counter unu)))))) (inc) counter' | ./target/debug/mita -doprompt 0
```

Expected: `42`, `da`, `nye`, and `2` respectively, with no Rust panic.

- [x] **Step 5: Check native build tests are not regressed**

Run: `cargo test --test native_build`

Expected: PASS or skipped when the native toolchain is unavailable. If a native test fails because of the nil/false equality change, update its expectation to the new semantics from the spec.

- [x] **Step 6: Do not commit unrelated changes**

This repository has pre-existing uncommitted work. Do not run `git add -A` or `git commit -a`. If a commit is explicitly requested, stage only:

```bash
git add tests/binding_test.rs \
        src/vm/isa.rs src/vm/exec.rs src/vm/builtins.rs \
        src/compiler/mod.rs runtime/mita_runtime.c \
        README.md docs/superpowers/specs/2026-11-19-bindings-and-nil-design.md \
        docs/superpowers/plans/2026-11-19-bindings-and-nil.md
```

and leave the pre-existing modifications in `AGENTS.md`, `README.md`, `docs/hilichurlian-naming.md`, `src/backend/mlir.rs`, `src/compiler/mod.rs`, `src/eval.rs`, `src/lib.rs`, `tests/eval_tests.rs`, `tests/native_build.rs`, and `tests/vm_tests.rs` to their owner unless explicitly asked.
