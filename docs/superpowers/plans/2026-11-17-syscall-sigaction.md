# MITA syscall / sigaction Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 为 MITA 增加 Linux 系统标准库第一批：raw `syscall`、进程 ID、`kill/raise`、B 方案 `sigaction` 回调、`sys_exit`，VM 和 native 都支持。

**Architecture:** VM 用 Rust `libc` builtins；信号回调使用注册时预构建的独立 handler VM。Native 用 C runtime 同名 `mita_*` 函数和闭包表；MLIR 后端增加 runtime-call builtin。`sys.mita` 提供高层包装，必须显式加载。

**Tech Stack:** Rust、`libc` crate、Linux syscalls、POSIX `sigaction`、MLIR/LLVM、C11 runtime。

**Spec:** `docs/superpowers/specs/2026-11-17-syscall-sigaction-design.md`

## Global Constraints

- 只支持 Linux：x86_64、aarch64、riscv64。
- `sigaction` 使用 B：异步回调 MITA closure（0 或 1 参数）。
- VM handler 使用注册时快照 + 预构建 handler VM；不重入主 VM。
- handler 在信号上下文运行，不保证 async-signal-safe；文档明确限制。
- `syscall` 返回原始 `long`；失败不自动 panic。
- `sys_exit` 用 `_exit`，不跑清理。
- `sigaction` 失败：VM panic，native `mita_panic`。
- `sys.mita` 不自动加载；测试/用户显式传文件。
- 不新增系统包；`libc` 是 Rust crate。
- 测试信号必须用子进程，断言 `status.code() == Some(N)`，不能只断言非零。

## Review Focus

- VM handler VM 是否真的预构建、信号到达时不再分配；主 VM 是否完全不被重入。
- `libc::sigaction` 结构体在目标架构上是否正确；x86_64 实跑，aarch64/riscv64 至少编译/可用时 qemu。
- Builtin 名、VM index、native symbol、arity、`sys.mita` 包装是否完全一致；不能有同名递归。
- `syscall` 1–7 参数在 VM 和 MLIR 中是否正确补齐；C ABI 是否是固定 7 个 `mita_value`。
- `sys_exit` 是否真的 `_exit`；信号测试是否断言精确退出码。
- `sys.mita` 是否显式加载，native build 是否包含它。

---

### Task 1: VM syscall / 进程 builtins

**Files:**
- Modify: `Cargo.toml`（add `libc = "0.2"`）
- Modify: `src/vm/builtins.rs`
- Modify: `src/compiler/mod.rs`
- Create: `sys.mita`
- Create: `tests/syscall_test.rs`

**Interfaces:**
- Produces VM builtins: `syscall`, `sys_getpid`, `sys_getppid`, `sys_getuid`, `sys_geteuid`, `sys_getgid`, `sys_getegid`, `sys_kill`, `sys_raise`, `sys_exit`.
- `sys.mita` wrappers: `getpid`, `getppid`, `getuid`, `geteuid`, `getgid`, `getegid`, `kill`, `raise_signal`.
- `sys_exit`/`syscall` are direct builtins, not wrapped.

- [x] **Step 1: 写失败测试**

`tests/syscall_test.rs`：用 `env!("CARGO_BIN_EXE_mita")` 启动子进程，显式传 `sys.mita` 和临时程序。

```rust
fn run_mita(source: &str) -> std::process::Output {
    // write source to temp file, run:
    //   mita sys.mita <prog>
}

#[test]
fn getpid_and_raw_syscall_agree() {
    let out = run_mita("(beru (getpid)) (beru (syscall 39 0 0 0 0 0 0))");
    // x86_64: both lines same positive number; aarch64/riscv64 use 172.
}

#[test]
fn sys_exit_uses_process_exit() {
    let out = run_mita("(sys_exit 42)");
    assert_eq!(out.status.code(), Some(42));
}
```

RED: builtins/sys.mita 不存在，子进程失败。

- [x] **Step 2: 添加 `libc` 依赖并实现 VM builtins**

- `builtin_syscall`: 1–7 args，使用 `libc::syscall` 分发 0–6 参数；返回 `Value::Number`。
- `builtin_getpid` 等：调用 `libc::getpid/getppid/getuid/geteuid/getgid/getegid`。
- `builtin_kill`/`builtin_raise`: `libc::kill`/`libc::raise`，失败 panic。
- `builtin_sys_exit`: `libc::_exit(code)`。
- `register_all()` 注册所有名字；`compiler::builtin_index` 同步映射。

- [x] **Step 3: 创建 `sys.mita`**

```lisp
(sada (
  (getpid (muhe () (sys_getpid)))
  (getppid (muhe () (sys_getppid)))
  (getuid (muhe () (sys_getuid)))
  (geteuid (muhe () (sys_geteuid)))
  (getgid (muhe () (sys_getgid)))
  (getegid (muhe () (sys_getegid)))
  (kill (muhe (pid sig) (sys_kill pid sig)))
  (raise_signal (muhe (sig) (sys_raise sig)))
))
```

- [x] **Step 4: 运行测试**

Run: `cargo test --test syscall_test`
Expected: PASS；`sys_exit` 子进程退出码 42。

- [x] **Step 5: 全量测试并提交**

Run: `cargo test`
Expected: 全部通过。

```bash
git add Cargo.toml Cargo.lock src/vm/builtins.rs src/compiler/mod.rs sys.mita tests/syscall_test.rs
git commit -m "feat: add VM syscall and process builtins"
```

---

### Task 2: VM sigaction B 与 handler VM

**Files:**
- Create: `signal.mita`
- Modify: `src/vm/exec.rs`（`run_with_args`、`globals_snapshot`）
- Create: `src/vm/signal.rs`
- Modify: `src/vm/mod.rs`
- Modify: `src/vm/builtins.rs`
- Modify: `src/compiler/mod.rs`
- Modify: `tests/syscall_test.rs`

**Interfaces:**
- `VM::globals_snapshot(&self) -> HashMap<String, Value>`
- `VM::run_with_args(&mut self, closure: Rc<Closure>, args: &[Value]) -> Value`
- `sys_sigaction(sig, handler, flags)` builtin.
- `signal.mita` wrapper: `(sigaction (muhe (sig handler flags) (sys_sigaction sig handler flags)))`.

- [x] **Step 1: 写失败测试**

在 `tests/syscall_test.rs` 增加（信号程序需要 `mita sys.mita signal.mita <prog>`；可以在测试 helper 里增加 `run_mita_with_libs`）：

```rust
#[test]
fn signal_handler_runs_mita_closure() {
    let out = run_mita(
        "(sigaction 10 (muhe (sig) (sys_exit 42)) 0) (raise_signal 10)",
    );
    assert_eq!(out.status.code(), Some(42));
}

#[test]
fn zero_arg_signal_handler() {
    let out = run_mita(
        "(sigaction 10 (muhe () (sys_exit 43)) 0) (raise_signal 10)",
    );
    assert_eq!(out.status.code(), Some(43));
}
```

RED: `sys_sigaction` 未实现。

- [x] **Step 2: 实现 `VM::run_with_args` / globals snapshot**

- `run_with_args` 把 args 放进 X10.. 后调用 `run`。
- `globals_snapshot` 克隆 `globals`。

- [x] **Step 3: 实现 signal registry**

`src/vm/signal.rs`：

- `HandlerVm { vm: VM, closure: Rc<Closure>, arity: usize }`
- `static mut HANDLERS: Vec<Option<HandlerVm>>`
- `extern "C" fn trampoline(sig: c_int)`
- `install(sig, handler: Option<Rc<Closure>>, flags) -> Result<(), String>`：
  - 用 `libc::sigprocmask(SIG_BLOCK)` 包住 registry 更新和 `sigaction`。
  - 预构建 VM：`VM::new`、`register_all`、注入 `globals_snapshot`。
  - closure arity 0/1；保存。
- handler `nil` -> `SIG_DFL`；`nye` -> `SIG_IGN`。
- trampoline 取预构建 VM，调用 `run_with_args`，不新建 VM。

- [x] **Step 4: 注册 `sys_sigaction`**

- `sys_sigaction` 解析 sig/handler/flags，调用 `signal::install`。
- `register_all()` 和 `compiler::builtin_index` 同步。
- 创建 `signal.mita`，加入 `sigaction` 包装。

- [x] **Step 5: 运行测试**

Run: `cargo test --test syscall_test`
Expected: PASS；两个 handler 退出码 42/43。

- [x] **Step 6: 全量测试并提交**

```bash
git add src/vm/exec.rs src/vm/signal.rs src/vm/mod.rs src/vm/builtins.rs src/compiler/mod.rs signal.mita tests/syscall_test.rs
git commit -m "feat: add VM sigaction with async MITA handlers"
```

---

### Task 3: Native syscall / 进程 runtime 与 MLIR

**Files:**
- Modify: `runtime/mita_runtime.h`
- Modify: `runtime/mita_runtime.c`
- Modify: `src/backend/mlir.rs`
- Create/Modify: `tests/native_syscall_test.rs`

**Interfaces:**
- C symbols: `mita_syscall`, `mita_getpid`, `mita_getppid`, `mita_getuid`, `mita_geteuid`, `mita_getgid`, `mita_getegid`, `mita_kill`, `mita_raise`, `mita_sys_exit`.
- MLIR `Builtin::Runtime { name, arity }` and `syscall` special padding.

- [x] **Step 1: 写失败测试**

`tests/native_syscall_test.rs`：构建 `sys.mita` + 临时程序，运行：
- `(beru (getpid))` 输出正数。
- `(sys_exit 42)` 退出码 42。
- `(syscall ...)` 与 getpid 一致。

RED: native 未注册这些 builtin，编译失败。

- [x] **Step 2: C runtime**

- `mita_syscall` 固定 7 个 `mita_value` 参数，内部 `syscall(nr, a1..a6)`。
- `mita_getpid` 等返回 `mita_int`。
- `mita_kill`/`mita_raise`/`mita_sys_exit`；`sys_exit` 调 `_exit`。
- header 增加原型。

- [x] **Step 3: MLIR 后端**

- `Builtin` 增加 `Runtime { name: &'static str, arity: usize }`。
- `builtin_for` 映射所有新名字（`sys_getpid` -> `mita_getpid` 等）。
- `syscall` 特殊处理 1–7 args，补 nil 到 7，调用 `mita_syscall`。
- `DECLS` 增加 `llvm.func` 声明（`mita_syscall` 7 个 `VALUE_TY`）。
- `gen_call` 处理 Runtime arity。

- [x] **Step 4: 运行 native 测试**

Run: `PATH=/usr/lib/llvm-19/bin:$PATH cargo test --test native_syscall_test`
Expected: PASS。

- [x] **Step 5: 全量测试并提交**

```bash
git add runtime/mita_runtime.h runtime/mita_runtime.c src/backend/mlir.rs tests/native_syscall_test.rs
git commit -m "feat: add native syscall and process runtime"
```

---

### Task 4: Native sigaction B、跨平台验证与文档

**Files:**
- Modify: `runtime/mita_runtime.c`
- Modify: `runtime/mita_runtime.h`
- Modify: `src/backend/mlir.rs`
- Modify: `tests/native_syscall_test.rs`
- Modify: `README.md`
- Modify: `AGENTS.md`
- Modify: `docs/superpowers/specs/2026-11-17-syscall-sigaction-design.md`（状态改为“已实施”）

**Interfaces:**
- C `mita_sigaction(sig, handler, flags)`.
- Native signal tests assert `Some(42)`/`Some(43)`.

- [x] **Step 1: 写失败测试**

`tests/native_syscall_test.rs` 增加（构建输入包含 `sys.mita signal.mita`）：
- `(sigaction 10 (muhe (sig) (sys_exit 42)) 0) (raise_signal 10)` -> exit 42。
- 0 参数 handler -> 43。
- 分别构建 x86_64；`MITA_TEST_CROSS=1` 时 aarch64/riscv64 qemu。

RED: `mita_sigaction` 未实现。

- [x] **Step 2: C signal runtime**

- `static mita_value signal_handlers[NSIG]`。
- `mita_sigaction`: 保存 closure，`sigaction` 安装 trampoline；`SIG_DFL`/`SIG_IGN` 处理。
- trampoline: 根据 closure arity 传 0/1 个参数，调用 `mita_call`。
- 文档注明 async-signal-safety 限制。

- [x] **Step 3: MLIR 映射**

- `builtin_for` 增加 `sys_sigaction` -> `mita_sigaction`（3 args）。
- `DECLS` 增加声明。

- [x] **Step 4: 跨平台测试**

Run:

```bash
PATH=/usr/lib/llvm-19/bin:$PATH cargo test --test native_syscall_test
PATH=/usr/lib/llvm-19/bin:$PATH MITA_TEST_CROSS=1 cargo test --test native_syscall_test -- --nocapture
```

Expected: x86_64 本机通过；aarch64/riscv64 qemu 通过（如 qemu 支持信号；否则记录 skip 原因）。

- [x] **Step 5: 文档**

- README：`sys.mita` / `signal.mita` 用途、显式加载、B 的安全限制、示例。
- AGENTS：新 builtins、native symbols、`sys.mita`/`signal.mita` 加载方式。
- 设计状态改为已实施。

- [x] **Step 6: 提交**

```bash
git add runtime/mita_runtime.c runtime/mita_runtime.h src/backend/mlir.rs tests/native_syscall_test.rs README.md AGENTS.md docs/superpowers/specs/2026-11-17-syscall-sigaction-design.md
git commit -m "feat: add native sigaction and document system library"
```
