# MITA syscall / sigaction 标准库设计

- 日期：2026-11-17
- 状态：已实施
- 范围：Linux 系统标准库第一批

## 意图

给 MITA 增加低层系统能力，先从 `syscall`、进程 ID、`kill/raise`、`sigaction` 开始，为后续 io/GPIO/自动化脚本打基础。

## 目标

- 新增 `sys.mita` / `signal.mita` 标准库包装。
- VM 和 native（MLIR）后端都支持。
- `sigaction` 使用 **B：异步回调 MITA closure**。
- 支持 x86_64 / aarch64 / riscv64 Linux。
- 提供可重复的 subprocess 测试，验证信号回调真的执行。

## 非目标

- 不做 Windows/macOS。
- 不实现完整 POSIX 信号语义（信号掩码、嵌套信号、`sigsuspend` 等后续再加）。
- 不保证 handler 是 async-signal-safe；这是 B 的固有限制。
- 不改 tree interpreter；标准库面向 VM 和 native。

## API 第一批

用户直接可用的 builtin：

```lisp
(syscall nr a1 a2 a3 a4 a5 a6) ; 1–7 个参数，缺省补 0
(sys_exit code)                ; 直接 _exit，不返回
```

`sys.mita` 包装的进程函数：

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

`signal.mita` 包装信号函数：

```lisp
(sada (
  (sigaction (muhe (sig handler flags) (sys_sigaction sig handler flags)))
))
```

`sys.mita` / `signal.mita` 不会被 CLI 或 `build_files` 自动加载；使用方式为显式输入：

```bash
mita sys.mita signal.mita odomu.mita app.mita
mita build sys.mita signal.mita app.mita -o app
```

## 内建名 / native 符号 / arity

| 用户 API | VM builtin | native C symbol | arity |
|---|---|---|---|
| `syscall` | `syscall` | `mita_syscall` | 1–7（MLIR 补齐到 7） |
| `getpid` | `sys_getpid` | `mita_getpid` | 0 |
| `getppid` | `sys_getppid` | `mita_getppid` | 0 |
| `getuid` | `sys_getuid` | `mita_getuid` | 0 |
| `geteuid` | `sys_geteuid` | `mita_geteuid` | 0 |
| `getgid` | `sys_getgid` | `mita_getgid` | 0 |
| `getegid` | `sys_getegid` | `mita_getegid` | 0 |
| `kill` | `sys_kill` | `mita_kill` | 2 |
| `raise_signal` | `sys_raise` | `mita_raise` | 1 |
| `sigaction` | `sys_sigaction` | `mita_sigaction` | 3 |
| `sys_exit` | `sys_exit` | `mita_sys_exit` | 1 |

`sys_exit` 和 `syscall` 不经过 `sys.mita` 包装，避免同名递归。

## 信号回调语义（B）

- `handler` 是 MITA closure：
  - 0 参数：`(muhe () ...)`
  - 1 参数：`(muhe (sig) ...)`，收到信号号
- `handler = nil`：恢复 `SIG_DFL`
- `handler = nye`：设为 `SIG_IGN`
- `flags` 直接传给 `sigaction`；`signal.mita` 的 `sigaction` 包装接收 3 个参数。
- handler 在信号上下文异步执行。**禁止依赖 malloc/print/list/string 等非 async-signal-safe 操作**；建议只做算术、`syscall`、`sys_exit`、`kill` 等。

### VM 实现

信号 handler 不能直接重入当前 VM。注册 `sigaction` 时：

1. 克隆当前 `VM.globals` 快照。
2. **预构建**一个独立 handler VM：`VM::new()`、注册 builtins、注入 globals 快照。
3. 保存 closure 和 handler VM。
4. 用 `libc::sigaction` 安装 Rust `extern "C"` trampoline。
5. 注册/更新期间用 `sigprocmask` 阻塞信号。

信号到达时**不再分配** handler VM：trampoline 直接取预构建的 VM，按 closure arity 传入信号号或 nil，调用新增的 `VM::run_with_args`。handler VM 的全局修改不会回写主 VM；这是 B 在 VM 上的已知限制。

registry 用 `static mut` 保存 `HandlerVm { vm: VM, closure: Rc<Closure>, arity: usize }`；信号只在同一线程投递，VM 本身单线程。即使如此，handler 仍不是 async-signal-safe；文档明确这是 best-effort。

`libc::sigaction` 和 `libc::sigaction` 结构体按目标架构由 `libc` crate 提供；x86_64 本机必须测试，aarch64/riscv64 至少做编译检查。如果某个目标出现 struct 布局不匹配，退回 `rt_sigaction` + 内核 ABI 结构体，不改用户 API。

### Native 实现

C runtime 增加：

```c
mita_value mita_syscall(mita_value nr, mita_value a1, mita_value a2,
                        mita_value a3, mita_value a4, mita_value a5,
                        mita_value a6);
mita_value mita_getpid(void);
...
mita_value mita_sigaction(mita_value sig, mita_value handler, mita_value flags);
```

- `mita_sigaction` 把 closure 存入 `static mita_value handlers[NSIG]`，安装 C trampoline。
- trampoline 用 `mita_call(handler, args, argc)` 调用编译后的 closure。
- handler 的 argc 由 closure 的 arity 决定（0 或 1）。
- 与 VM 一样，handler 在信号上下文运行，不保证 async-signal-safe。

## 值/参数约定

- 所有系统调用参数/返回值都是 MITA number（i64）。
- `syscall` 缺省参数按 0 传入；返回值是原始 `long`，失败时可能是负 errno，不自动 panic。
- `sys_exit` 调用 `_exit(code)`，不跑清理；VM 用 `libc::_exit`，native C 函数标记 `_Noreturn`。
- `sigaction` 返回 nil；失败时 VM panic，native `mita_panic` abort（与现有错误约定一致）。

## MLIR 代码生成

- `builtin_for` 增加：
  - `sys_getpid` 等 0 参数 runtime call
  - `sys_kill` / `sys_raise` / `sys_exit` / `sys_sigaction` 固定 arity
  - `syscall` 特殊处理：1–7 个参数，补齐到 7 个 `nil` 后调用 `@mita_syscall`
- `DECLS` 增加对应 `llvm.func` 声明。
- 参数统一 `!llvm.struct<(i64, i64)>`。
- `syscall` 的 C ABI 使用 7 个 `mita_value` 参数（不是原始 i64），方便复用现有值构造。

## 测试

### VM

测试统一用子进程：`mita sys.mita signal.mita <program>`，避免 `_exit`/信号杀死测试进程。

- `(getpid)` 返回正数，且与 Rust `libc::getpid()` 一致。
- `(syscall SYS_getpid ...)` 与 `(getpid)` 一致（按 host arch 选择 syscall 号）。
- `(sys_exit 42)` 在子进程中退出码 42。
- 信号回调：
  - 子进程程序：`(sigaction 10 (muhe (sig) (sys_exit 42)) 0) (raise_signal 10)`
  - 断言 `status.code() == Some(42)`（不能只断言非零；默认信号死亡时 `code()` 是 `None`）。
  - 0 参数 handler 版本断言 `Some(43)`。

### Native

- 同样的 `sys_exit` 子进程测试；构建输入必须显式包含 `sys.mita`。
- 同样的 SIGUSR1 回调测试，编译成 ELF 后运行，断言 `Some(42)`/`Some(43)`。
- x86_64 本机必须跑；aarch64/riscv64 的 syscall/sigaction 至少编译通过（qemu 运行如工具可用）。

### CI

- 不新增系统包；`libc` 是 Rust crate。
- 测试用 `Command` 启动子进程，不向测试进程自身发信号。

## 依赖

- VM：新增 `libc = "0.2"`。
- Native：C runtime 使用 `<unistd.h>`、`<signal.h>`、`<sys/syscall.h>`。

## 风险

- **B 的 async-signal-safety**：handler 调用分配/打印可能崩溃；文档明确限制。
- **VM 快照**：handler 看不到注册后的全局变化；后续可改为共享 globals 或队列。
- **信号竞态**：注册/恢复期间用 `sigprocmask` 阻塞信号。
- **跨架构 syscall 号**：`syscall` 是原始接口，用户负责传正确号；高层 `getpid` 等用 libc 包装。
- **C ABI**：7 个 `mita_value` 参数在三种目标上必须一致；用现有 struct ABI 测试覆盖。
