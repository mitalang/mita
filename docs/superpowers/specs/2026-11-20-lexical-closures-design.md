# MITA 词法闭包设计（M2）

- 日期：2026-11-20
- 状态：待实施
- 范围：VM 优先；tree/native 本里程碑不支持捕获
- 前置：M1 绑定语义与全局变量
- 后续：M2.5 可变捕获 / cell；M3 宏

## 意图

M1 已经把“全局绑定”和 `nil`/`nye` 语义做对。M2 解决 MITA 最核心的语义缺口：lambda 目前只是“没有环境的函数指针”，返回的闭包记不住定义它的局部变量。

M2 让 VM 支持真正的词法闭包：lambda 创建时捕获当前可见的局部绑定，之后即使外层函数返回，闭包仍能读到这些值。

## 目标

1. VM 中，lambda 可以捕获定义位置可见的局部变量：
   - 函数参数；
   - `zido` 绑定；
   - 外层 lambda 的局部变量（多层嵌套）。
2. 闭包可以返回、存入全局、作为参数传递、多次调用。
3. 嵌套闭包可以把祖父/更外层的变量通过中间 lambda 转发（upvalue forwarding）。
4. 捕获采用**按值快照**：闭包创建时复制当前值；之后外层 `movo` 不改变闭包看到的值。
5. `movo` 直接作用于“已被捕获的变量”时，在编译期报明确错误：
   `movo: cannot assign captured variable <name>`。
6. 每个新特性都有永久测试，测试文件为 `tests/closure_test.rs`。

## 非目标

- 不做可变 upvalue / `set!` 捕获（M2.5）。
- 不做 tree 的闭包捕获；tree 仍只适合特殊形式参考测试。
- 不做 native 闭包环境；native 继续对捕获报 `lambda captures outer variable`。
- 不做 `letrec` / 局部递归函数。
- 不做宏、条件系统、模块、GC。

## 语义细节

### 什么算“捕获”

- 局部参数、`zido` 绑定、外层 lambda 的局部变量：捕获为 upvalue。
- 全局变量（`movo` 定义的全局、`sada` 定义的函数）：不捕获，继续走 `GETGLOBAL` / `SETGLOBAL`。
- 预定义值（`da`/`nye`/`nya`/`nil`/数字）：不捕获，继续走常量。
- 当前 lambda 自己的局部变量：不捕获，继续走寄存器。

### 捕获时机

- `MAKE_CLOSURE` 执行时，对每个 `Local(reg)` 描述符复制当前寄存器的值到新的 `Rc<RefCell<Value>>`。
- 对 `Upvalue(idx)` 描述符，克隆外层闭包的同一个 cell（用于祖父变量转发）。
- 因此闭包捕获的是**创建瞬间的值**，不是活引用。

### 嵌套与转发

编译 `(muhe (a) (muhe (b) (muhe (c) a)))` 时：

- 最外层 lambda 的 `a` 是局部。
- 中间 lambda 即使自己的 body 不直接引用 `a`，也要把 `a` 捕获为自己的 upvalue，供最内层使用。
- 最内层把 `a` 捕获为 `Upvalue(中间 lambda 的索引)`。

运行时形成链：外层 cell → 中间 closure.upvalues → 内层 closure.upvalues。

### `movo` 限制

- 在 lambda 内对“来自外层词法作用域的变量”做 `movo`：编译期错误。
- 对自己参数/`zido` 局部做 `movo`：允许，和 M1 一样。
- 对全局做 `movo`：允许（SETGLOBAL，必须已存在）。
- 外层函数在闭包创建后 `movo` 自己的局部：允许，但闭包看到的是创建时的旧值（快照语义）。用测试固定该行为。

### 错误信息

- `movo: cannot assign captured variable <name>`
- 关闭 `Closure` 打印时保留现有格式，不在本里程碑改 `:u003e` typo。

## 方案对比

### A：按值快照 + upvalue 描述符（选用）

- 复用现有 `Closure.upvalues: Vec<Rc<RefCell<Value>>>`。
- 新增 `FuncObject.upvalues: Vec<UpvalueDesc>`。
- 新增 `OP_MAKE_CLOSURE`、`OP_GETUPVAL`。
- 优点：改动集中在 compiler/VM；不改变寄存器/局部变量布局；能覆盖返回闭包、嵌套闭包、高阶函数、全局存储。
- 缺点：捕获不可变；`movo` 捕获变量需报错；后续 M2.5 要升级为 cell。

### B：把所有局部变量装箱成 cell

- 每个参数/`zido` 局部都是 `Rc<RefCell<Value>>`。
- 优点：支持可变捕获，语义最完整。
- 缺点：要改 VM 帧布局、所有局部读写 opcode、尾调用保存/恢复；风险大，M2 一次做完会拖慢宏/条件系统。

### C：只在 tree 解释器实现闭包

- 优点：改动小。
- 缺点：CLI 走 VM，用户看不到；排除。

## 实现轮廓

1. `src/vm/value.rs`
   - 新增 `UpvalueDesc { Local(u8), Upvalue(u16) }`。
   - `FuncObject` 增加 `pub upvalues: Vec<UpvalueDesc>`。
2. `src/vm/isa.rs`
   - 新增 `OP_MAKE_CLOSURE`、`OP_GETUPVAL` 和反汇编。
3. `src/compiler/mod.rs`
   - `Compiler` 增加 `upvalues`、`upvalue_names`、`capture_env`。
   - `compile_lambda` 改为 `&mut self`，构建子编译器的捕获环境。
   - 子编译器解析自由变量：自身 locals → 自身 upvalues → 父捕获环境 → 预定义 → 全局。
   - 嵌套 lambda 触发父级 upvalue 转发。
   - `muhe` 和顶层 `sada` 的闭包创建改用 `MAKE_CLOSURE`。
   - `compile_setq` 检测捕获变量并报错。
4. `src/vm/exec.rs`
   - `OP_MAKE_CLOSURE`：按描述符复制当前寄存器或克隆外层 upvalue cell。
   - `OP_GETUPVAL`：从当前 closure 的 upvalue cell 读值。
5. `tests/closure_test.rs`
   - 永久测试，覆盖下列行为。
6. README/AGENTS
   - 记录 M2 的捕获语义与限制。

## 永久测试清单

VM 测试（`tests/closure_test.rs`）：

1. 返回闭包捕获函数参数：`make_adder`。
2. 两个闭包捕获不同值、互不影响。
3. 捕获 `zido` 绑定。
4. 捕获多个局部变量。
5. 三层嵌套闭包捕获祖父变量（转发）。
6. 捕获闭包传给高阶函数并调用。
7. 捕获 variadic 参数（rest list）。
8. 闭包存入全局（`movo`）后调用。
9. 同一个闭包多次调用。
10. 内层 `zido` 遮蔽外层绑定，闭包捕获内层值，出作用域后仍可用。
11. 快照语义：闭包创建后外层 `movo`，闭包仍看到旧值。
12. `movo` 捕获变量在编译期报错。
13. 非捕获 lambda 仍正常工作（回归）。
14. 闭包在 `ka` 分支中创建并返回。
15. `sada` 返回的闭包在后续顶层调用（跨 top-level form）。

跨后端：

- tree：不新增闭包测试；现有 tree 特殊形式测试不回归。
- native：现有非捕获 lambda 测试不回归；捕获仍报错。

## 风险

- `compile_lambda` 改为 `&mut self` 后，父编译器在编译子 lambda 期间会被可变借用；需要避免同时借用 `capture_env`，先克隆 bindings。
- 嵌套转发需要确保中间 lambda 的 `FuncObject.upvalues` 在 body 编译完成后才最终复制。
- 快照语义可能让用户误以为可变捕获可用；README 必须明确，并用测试固定。
- `movo` 捕获检测需要同时看 `upvalue_names` 和 `capture_env`，否则会错误地走 `SETGLOBAL`。
- 现有 `native_build` 的 `lambda captures outer variable` 行为不能被破坏。

## 验收

- `cargo test` 全绿。
- `tests/closure_test.rs` 全部通过（至少 15 个测试）。
- 手工验证：
  - `(sada ((make_adder (muhe (n) (muhe (x) (celi x n)))))) ((make_adder 2) 3)` → `5`
  - `(sada ((outer (muhe (a) (muhe (b) (muhe (c) (celi (celi a b) c))))))) (((outer 1) 2) 3)` → `6`
  - `(zido ((n 10)) ((muhe (x) (celi x n)) 5))` → `15`
  - `movo` 捕获变量 → `cannot assign captured variable`
- native 非捕获测试不回归；tree 现有测试不回归。

## R2 后续更新（2026-11-20）

已完成完整 cell 化：命名局部变量存于 `CallFrame.cells`，`LOADCELL`/`STORECELL`
访问；闭包通过 `MAKE_CLOSURE` 共享同一 `Rc<RefCell<Value>>` cell，`SETUPVAL`
修改捕获变量。定义帧、兄弟闭包、嵌套闭包都能看到更新。

## 实施记录（2026-11-20）

已完成。`cargo test` 156 passed / 0 failed；`tests/closure_test.rs` 有 23 个永久测试；
`tests/native_build.rs` 新增 `native_rejects_capturing_lambda`，并把工具发现扩展到
`/usr/lib/llvm-*/bin`，避免有 LLVM 但不在 `PATH` 时静默跳过 native 测试。

实现：
- `FuncObject.upvalues` + `UpvalueDesc::{Local, Upvalue}`。
- `Compiler` 的 `upvalues` / `upvalue_names` / `capture_env`；`compile_lambda` 构建
  捕获环境，并通过 `ensure_upvalue` 把祖父变量转发给嵌套 lambda。
- `OP_MAKE_CLOSURE` 按描述符复制局部值到新的 `Rc<RefCell<Value>>` cell；
  `OP_GETUPVAL` 读取；`OP_TAIL` / `OP_CALL` 对捕获闭包正常工作。
- `compile_expr` 和 `compile_call` 都按 locals → upvalues → capture_env → 预定义/全局
  的顺序解析，捕获的函数可以按名字调用，也可以遮蔽 builtin。
- `movo` 对捕获变量（含祖父捕获）在编译期报
  `movo: cannot assign captured variable <name>`。

Review 后补强：
- 发现并修复 `compile_call` 只查 locals/global、不查 upvalue 的问题；新增 tail、
  non-tail、builtin-shadowing 三个测试。
- README 明确“捕获局部按值快照，但全局变量仍然 live”。
- native 测试工具发现修复，避免 18 个 native 测试静默 self-skip。

已知但本里程碑不处理：
- 捕获仍是按值快照；可变捕获 / `SETUPVAL` / cell 局部变量留给 M2.5。
- tree 仍不支持返回闭包/表达式头调用；native 仍对捕获报错。
- `movo` 捕获错误是原始 String panic，CLI 仍会打印 `Box<dyn Any>`；属于 M4。
- 闭包打印 `<closure f:u003e>` 的 typo 未改。

