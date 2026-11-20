# MITA 条件系统设计（M4 第一刀）

- 日期：2026-11-20
- 状态：已实施
- 范围：VM 优先；tree/native 暂不支持
- 前置：M1 绑定、M2 闭包、M3 宏
- 后续：M4.5 完整 condition/restart、source span、MITA stack trace

## 意图

MITA 目前用 Rust panic 表达所有错误，语言内无法捕获。M4 第一刀先提供可用的错误处理原语：

- `(raise value)`：抛出任意 MITA 值；
- `(guard handler body)`：捕获 body 的错误，调用 `handler(err)`；
- `(unwind_protect body cleanup)`：无论成功/失败都执行 cleanup；
- CLI 捕获错误后打印干净信息、重置 VM 状态、REPL 继续。

这一刀不追求 CL 的 condition/restart 全模型，也不做源码位置/stack trace；先让用户能写“出错后继续”的代码。

## 目标

1. `raise` 可以抛任意 `Value`（数字、符号、字符串、列表、闭包等）。
2. `guard`：
   - body 是零参 thunk，捕获当前词法环境；
   - handler 是一参闭包，接收错误值；
   - body 成功：返回 body 值，不调用 handler；
   - body 失败：返回 handler 的结果；
   - handler 自己失败：向外传播。
3. `unwind_protect`：
   - body 与 cleanup 都是零参 thunk；
   - body 成功：执行 cleanup，返回 body 值；
   - body 失败：执行 cleanup，然后重新抛出原错误；
   - cleanup 失败：cleanup 的错误覆盖原错误；
   - cleanup 的返回值被忽略。
4. 捕获范围：
   - 显式 `raise`；
   - 现有 VM/builtin 的 Rust panic（`div 0`、未定义变量、arity 等）作为字符串错误；
   - 其他 Rust panic 作为字符串错误（第一刀先统一，避免 REPL 被内部 panic 卡死）。
5. CLI：
   - `mita::Error`、`MitaRaise`、`&str`/`String` panic 都打印为一行错误；
   - 每次错误后重置 VM 的 frames/regs/stack，保留 globals/sockets；
   - REPL 继续。
6. 每个新特性都有永久测试（`tests/condition_test.rs`）。

## 非目标

- 不做 CL condition/restart、handler-bind、restart-case。
- 不做 `syntax-rules` 之外的 hygiene。
- 不做源码 span / 调用栈回溯（M4.5）。
- 不做 tree/native 的条件系统。
- 不把所有 builtin 改成 `Result`；第一刀用 panic 边界统一。
- 不做事务/回滚；globals、文件、socket 副作用不会因错误回滚。

## 语义决策

### `raise`

```lisp
(raise 42)
(raise 'boom)
(raise (upa 1 '()))
```

- 编译为 `OP_RAISE`，把任意 `Value` 放入线程本地槽，然后 panic 一个 `MitaRaise` 标记。
- 没有 guard 时，CLI 读取槽并打印值。

### `guard`

语法：`(guard handler body)`。

- `handler` 必须是求值为一参闭包的表达式。
- `body` 编译成 `(muhe () body)` 的零参闭包，捕获当前词法环境。
- 运行时：
  - 清空线程本地 raise 槽；
  - 临时把 VM 的 `frames` 换出，body 在空 frame 栈上运行到结束；
  - 成功：恢复调用者 frames/regs/stack，返回 body 值；
  - 失败：恢复调用者状态，取错误值，调用 handler；
  - handler 在隔离 frame 栈上运行，结束后恢复调用者状态；
  - handler 失败：恢复状态后向外重新抛出。
- 错误值：
  - 显式 raise：原始 `Value`；
  - `mita::Error`：字符串；
  - `&str`/`String` panic：字符串；
  - 其他：`"panic"`。
- globals、sockets、libraries 不隔离；guard 不是事务。

### `unwind_protect`

语法：`(unwind_protect body cleanup)`。

- body/cleanup 都编译为零参 thunk。
- 先运行 body；无论成功/失败，都运行 cleanup。
- 成功：返回 body 值。
- 失败：cleanup 成功后重新抛出原 payload；cleanup 失败则抛 cleanup 的 payload。
- cleanup 的返回值忽略。
- 原 raise 槽在 cleanup 成功时保留，供外层 guard 读取；cleanup 自己 raise 会覆盖它。

### 错误值类型

- 第一刀不新增 `Value::Error`；错误值是普通 MITA 值。
- 显式 raise 保留原类型；内建错误用 `Value::String`。
- handler 可以检查/返回任意值。

### CLI 恢复

- `main.rs` 的 catch 分支处理：
  - `mita::Error` → 打印 `err.0`；
  - `MitaRaise` → 取槽值并打印；无值打印 `uncaught raise`；
  - `&str`/`String` → 打印；
  - EOF 仍退出；
  - 其他 → 重新 panic（保留内部 bug 可见性）。
- 打印后调用 `VM::reset_after_error()`：清空 frames/stack，regs 置 Nil；globals/sockets 保留。
- 编译错误发生在 `vm.run` 前，重置也安全。

## 方案对比

### A：panic 边界 + frame 栈交换（选用）

- 复用现有 panic 体系；用 `catch_unwind` 在 guard/unwind 边界捕获。
- 通过临时换出 `frames` 让 body/handler 以“顶层 run”方式跑完，避免重构 VM 循环。
- 优点：改动集中，能立即捕获现有 builtin 错误；不要求全量 Result 化。
- 缺点：捕获内部 Rust panic；无堆栈；错误值是字符串/值混合。

### B：Value::Error + 全量 Result 化

- 语义最干净，但需要改几十个 builtin 和所有 CALL/TAIL 分支；M4 第一刀太大。
- 后续 M4.5 再逐步迁移。

### C：只在 CLI 层 catch，不提供语言内 guard

- 改动最小，但用户不能在语言内恢复；不满足 M4 目标。

## 实现轮廓

1. 新增 `src/vm/error.rs`：
   - thread-local raise 槽；
   - `MitaRaise` 标记；
   - `raise_value` / `take_raise_value` / `clear_raise_value`。
2. `src/vm/isa.rs`：`OP_RAISE`、`OP_GUARD`、`OP_UNWIND_PROTECT` + disasm。
3. `src/compiler/mod.rs`：
   - 特殊形式 `raise` / `guard` / `unwind_protect`；
   - 零参 thunk 编译 helper；
   - 保留名列表。
4. `src/vm/exec.rs`：
   - opcode 执行；
   - `run_guarded` / `run_unwind_protect`；
   - frame/reg/stack 交换与恢复；
   - `payload_to_value`。
5. `src/main.rs`：
   - 处理 `MitaRaise` / 字符串 panic；
   - `VM::reset_after_error`。
6. `tests/condition_test.rs`：永久测试。
7. README/AGENTS。

## 永久测试清单

1. `guard` 成功返回 body 值，不调用 handler。
2. `guard` 捕获 `(raise 42)`，handler 返回 42。
3. `guard` 捕获符号/列表 raise 值。
4. `guard` 捕获 `div 0`，handler 得到非空错误值。
5. `guard` 捕获未定义变量/arity 错误。
6. handler 捕获局部变量（`zido`/参数）。
7. 嵌套 guard：内层捕获，外层不受影响。
8. handler 自己 raise → 外层 guard 捕获。
9. guard 后调用者局部变量/寄存器不被破坏。
10. guard body 中的尾递归/普通函数调用正常。
11. `unwind_protect` 成功：cleanup 执行，返回 body 值。
12. `unwind_protect` 失败：cleanup 执行，错误继续传播。
13. cleanup 的返回值被忽略。
14. cleanup 自己失败：覆盖原错误。
15. `unwind_protect` 嵌套 guard 组合。
16. `raise` 在 guard 外：CLI 干净打印并继续（手工/子进程测试可选）。
17. guard 捕获内建错误后 VM 仍能继续执行下一表达式。
18. `raise` 一个闭包/列表值，handler 原样返回。

## 风险

- panic 边界会捕获内部 bug；第一刀接受，M4.5 用显式错误值收窄。
- frame 栈交换要求恢复 regs/stack；测试必须覆盖 guard 后局部变量。
- handler 必须是闭包；非闭包给明确错误。
- `unwind_protect` 的 raise 槽在 cleanup 成功/失败时的保留/覆盖要测。
- CLI 捕获所有字符串 panic 会改变“错误即退出”的旧行为；文档说明。
- tree/native 不支持条件；不要给它们加测试。

## 验收

- `cargo test` 全绿。
- `tests/condition_test.rs` 全部通过。
- 手工：
  - `(guard (muhe (e) 99) (gusha 1 0))` → 99
  - `(guard (muhe (e) e) (raise 42))` → 42
  - `(unwind_protect 42 (movo x 1))` → 42，x=1
  - REPL 里 `(gusha 1 0)` 打印错误后还能继续下一行。

## 实施记录（2026-11-20）

已完成。`cargo test` 259 passed / 0 failed；`tests/condition_test.rs` 有 38 个永久测试。

- 新增 `src/vm/error.rs`（线程本地 raise 槽 + `MitaRaise`）。
- 新增 `OP_RAISE` / `OP_GUARD` / `OP_UNWIND_PROTECT`。
- `guard` / `unwind_protect` 通过临时换出 VM frame 栈运行 thunk，恢复 caller
  frames/regs/stack；handler/cleanup 在隔离环境中运行。
- 显式 raise 保留原 Value；内建 panic 转换为字符串错误值。
- `unwind_protect` 在 cleanup 前保存、cleanup 成功后恢复原始 raise 值，避免 cleanup 内的 guard 清空它。
- CLI 捕获 `mita::Error`、`MitaRaise`、`&str`、`String`，打印干净错误，
  `VM::reset_after_error()` 清空瞬态状态，REPL 继续；文件加载错误以退出码 1 结束。
- 原 `sys.mita` 的 `raise` 信号 helper 改名为 `raise_signal`，避免与条件形式
  `raise` 冲突；相关测试/文档同步。
- 表面形式初始用 `unwind_protect`（下划线）；reader hardening 后同时支持 `unwind-protect`（连字符）。
- 自定义 panic hook 只在 `catch_suppressed` 保护区内抑制 panic；保护区外的内部 panic 仍会打印并退出。
- guard/unwind thunk 携带独立的 `top_level_origin`：顶层来源的 thunk 中 `movo` 可定义新全局，函数内的 thunk 仍只能更新已有全局。
- 核心 VM/builtin 错误改为 `RuntimeError { kind, message }`，`guard` 交付 `(error kind "message")` 列表；内部 Rust panic 不再被 `guard` 吞掉。
- `reset_after_error` 同时清理 raise 槽。
- `-doprompt 0` 修正为真正的布尔解析；CLI 测试不再输出 prompt。

已知限制：
- 仍是 panic 边界，不是完整 condition/restart；会捕获内部 Rust panic 为字符串。
- 已有 `line:col` token span 和 MITA 函数名/调用点 stack trace；仍无文件名、完整 source map。
- tree/native 不支持条件系统。
- globals/文件/socket 副作用不回滚。
- body/cleanup 是 thunk，handler 必须求值为一参闭包；`movo` 在闭包内会修改捕获 cell，定义帧仍是快照（R2b 完整 cell 化）。
- 顶层来源的 guard/unwind thunk 中，`movo` 可定义新全局；函数内的 thunk 仍只能更新已有全局。
