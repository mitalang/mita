# MITA 绑定语义与 Nil 一致性设计（M1）

- 日期：2026-11-19
- 状态：已实施
- 范围：VM 优先，tree/native 做兼容性修正
- 前置：无
- 后续：M2 词法闭包

## 意图

MITA 目前已经有三套执行路径：tree 解释器、寄存器 VM、MLIR/LLVM native。三者在 `nil`/`nye`/`'()` 上已经出现漂移；同时 VM 没有全局值绑定，函数里读未定义名字会退化成符号本身。M2 要做词法闭包，而闭包捕获的本质是“绑定”，所以先把绑定模型和 nil 语义做对。

M1 不追求功能多，而追求**一个可被后续闭包、宏、模块复用的稳定地基**。

## 目标

1. `nil`、`nya`、`'()` 表示同一个空值；`nye` 是独立的 false 值。
2. VM 支持全局值绑定：
   - 顶层 `movo` 可以定义全局；
   - 函数内可以读全局；
   - 函数内可以改已存在的全局；
   - 读未定义变量报错，不再得到符号。
3. VM 固定参数 lambda 做 arity 检查。
4. tree、VM、native 在 nil/false 上一致；tree 继续作为参考实现，不强行在本里程碑改成词法作用域。
5. 为 M2 的 `GETGLOBAL`/全局 cell 思路铺路。

## 非目标

- 不做词法闭包 / upvalue 捕获（M2）。
- 不做宏 / quasiquote（M3）。
- 不做条件系统（M4）。
- 不做模块（M5）。
- 不在 native 后端实现全局变量。
- 不解决 tree 的动态作用域；只修 nil/false 一致性。
- 不引入新关键字；复用 `movo` / `sada`。

## 语义决策

### Nil / false

MITA 有三个容易混淆的值：

| 源码 | 含义 | 运行时值 |
|---|---|---|
| `nil` | 空列表 / 空值 | `Value::Nil` |
| `nya` | 空值（MITA 词） | `Value::Nil` |
| `'()` | 空列表 | `Value::Nil` |
| `nye` | 假（bool false） | `Value::Bool(false)` |
| `da` | 真（bool true） | `Value::Bool(true)` |

规则：

- `(shato '() nil)` → `da`
- `(shato '() nya)` → `da`
- `(shato nye '())` → `nye`
- `(shato nye nil)` → `nye`
- 真值判断保持现状：只有 `da` 为真；`nye`、`nil`、`nya`、`'()` 都为假。

这匹配 tree 解释器当前行为，也符合“nil 是空列表，不是 false”的 Lisp 直觉；与 CL 的 `nil = false` 不同，MITA 保留独立的 `nye`。

### 全局绑定

采用“全局表 + 三个 opcode”的最小模型：

- `GETGLOBAL rd, name_idx`：从 `VM.globals` 读；不存在则 panic `undefined variable: <name>`。
- `DEFGLOBAL rd, name_idx`：创建或覆盖全局；顶层 `movo` 和 `sada` 使用。
- `SETGLOBAL rd, name_idx`：只更新已存在的全局；函数内 `movo` 使用；不存在则 panic `undefined variable: <name>`。

编译规则：

- Atom 读取顺序：局部寄存器 → 预定义值 → `GETGLOBAL`。
- `movo`：
  - 目标是局部参数/`zido` 变量 → 现有 `MV`；
  - 否则在顶层 → `DEFGLOBAL`；
  - 否则在函数内 → `SETGLOBAL`。
- `sada` 的函数定义继续在顶层编译期收集，运行时用 `DEFGLOBAL` 写入闭包。
- 调用位置继续使用现有 `OP_CALL` 的 `Value::Symbol` → `globals` 解析，保留 builtin 和 `lawakucha*` 选择器兼容性。
- 引用函数名作为值（例如 `(beru f)`）走 `GETGLOBAL`，打印闭包而不是符号。

边界：

- 顶层 `movo` 之后，同一编译单元、后续 REPL 行、后续文件都能读到。
- 函数内 `movo` 只能改已经存在的全局；拼写错误不会被悄悄创建成全局。
- `sada` 顶层函数名不再放进 `compiler.locals` 的 X3 别名表，避免 `(movo f ...)` 改寄存器而不是全局；函数调用仍通过 `OP_CALL` 的全局解析。

### Arity

- 固定参数 lambda：`enter_closure` 和 `OP_TAIL` 的 Closure 分支检查 `argc == num_params`。
- 不匹配时 panic：`arity mismatch: <name> expected <n> args, got <m>`。
- variadic lambda 保持现状：任意 argc，构造成列表。
- builtin 的 arity 不在本里程碑统一处理。

### 后端范围

- VM：完整实现上述语义。
- tree：`nil` 已经等于 `Nil`，`movo` 顶层已可定义全局；本里程碑只补 nil/false 对照测试，不改动态作用域。
- native：只把 `mita_equal` 从“nil == false”改为“nil 只等于 nil”；`constant_value` 已经映射 `nil`/`nya` 到 Nil。native 全局变量留到后续。
- 文档：README 的预定义变量表补充 `nil` 与 `nye` 的区别。

## 方案对比

### A：先做 M1 一致性 + 全局绑定（选用）

- 优点：改动集中在 compiler/VM 的绑定路径；低风险；先修掉会污染后续测试的 nil/nye 漂移；为 M2 的 upvalue/闭包提供全局 cell 基础。
- 缺点：用户感知最强的闭包要等 M2。

### B：直接做 M2 闭包

- 优点：一次解决核心抽象。
- 缺点：需要同时改编译器、VM、tree/native 的表示；没有统一的 nil/绑定语义时，测试基线不稳定；风险高。

### C：先做 M3 宏

- 优点：语法扩展最直观。
- 缺点：宏需要编译期求值和稳定绑定模型；建在当前地基上会返工。不选。

## 实现轮廓

1. `src/vm/isa.rs`
   - 新增 `OP_GETGLOBAL`、`OP_DEFGLOBAL`，保留 `OP_SETGLOBAL`。
   - 反汇编输出同步。
2. `src/compiler/mod.rs`
   - `predefined_value` 增加 `nil`。
   - Atom 自由变量改为 `GETGLOBAL`。
   - `compile_setq` 按局部/顶层/函数内分流。
   - `compile_muhe_into` 使用 `DEFGLOBAL`，移除顶层函数名的 X3 `locals` 别名。
3. `src/vm/exec.rs`
   - 执行 `GETGLOBAL`/`DEFGLOBAL`/`SETGLOBAL`。
   - `values_equal` 去掉 `Nil == Bool(false)`。
   - `enter_closure` / `OP_TAIL` 增加 arity 检查。
4. `src/vm/builtins.rs`
   - `values_eq` 同样去掉 `Nil == Bool(false)`。
5. `runtime/mita_runtime.c`
   - `mita_equal` 去掉 nil/false 等价。
6. `README.md`
   - 预定义变量处说明 `nil` = `nya` = `'()`，`nye` 是独立 false。
7. `tests/binding_test.rs`
   - VM 与 tree 的 nil/nye 对照。
   - 顶层全局定义、函数读取、函数修改、REPL 跨行。
   - 未定义变量、arity mismatch。
   - 现有测试回归。

## 风险

- 现有代码/测试可能依赖 `nye == '()` 或 `nil` 是符号；需要逐个修正并在提交说明中标注破坏性语义变更。
- `OP_SETGLOBAL` 从“插入或覆盖”改成“只更新”，需要确认 `sada` 的函数定义改用 `DEFGLOBAL` 后不会漏初始化。
- 移除顶层函数名的 X3 别名可能暴露已有的寄存器 clobber 问题；用现有测试和新增测试覆盖。
- native 只改 nil 等价，可能与 VM 的全局能力继续不一致；在 README/AGENTS 中明确 native 仍是子集。

## 验收

- `cargo test` 全绿。
- 新增 `tests/binding_test.rs` 覆盖上述语义。
- 手工验证：
  - `(movo counter 42) counter` → `42`
  - `(sada ((g (muhe () counter)))) (movo counter 42) (g)` → `42`
  - `(movo counter 1) (sada ((inc (muhe () (movo counter (celi counter unu)))))) (inc) counter` → `2`
  - `(shato '() nil)` → `da`
  - `(shato nye '())` → `nye`
  - `(sada ((f (muhe (x y) (celi x y))))) (f 1)` → arity mismatch
- `mita build` 的现有 native 测试不回归（本里程碑不新增 native 全局能力）。

## 实施记录（2026-11-19）

已完成。`cargo test` 132 passed / 0 failed，覆盖 VM、tree、native runtime、aarch64/riscv64 qemu 测试和 15 个新增绑定测试。

Review 后修正：
- `compile_cond` 只把**最后一个** quote clause 当作隐式 else；非最后的 `'x` clause 和 tree 一样跳过，避免提前截断后续 clause。
- `compile_let` 退出时恢复被遮蔽的 `locals` 条目（逆序处理重复名字），不再直接删除导致外层绑定丢失。

已知但本里程碑不处理（记入 M2/M4）：
- 组合选择器 `lakucha*` 仍只在调用位置可用，作为一等值会走 `GETGLOBAL`。
- `sada` 通过返回的 globals map 预置同名 nil，跨 REPL 行时可能覆盖已有同名全局。
- 顶层 `movo` 对 `nye`/`da`/`nil`/数字等预定义名无效；函数内则报未定义。
- VM 的 `'nil` 是 Nil，tree 的 `'nil` 是符号（与 `'da`/`'nye`/`'unu` 同类）。
- 未定义变量/arity 仍是原始 String panic，CLI 会打印 `Box<dyn Any>`；属于 M4 条件系统。
- 闭包打印 `<closure f:u003e` 的 `:u003e` 是既有 typo，未改。
- `compiler::builtin_index` 与 `register_all` 的 `sqrt`/`random` 索引互换是既有问题，未改。

