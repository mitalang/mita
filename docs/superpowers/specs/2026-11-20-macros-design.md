# MITA 宏系统设计（M3）

- 日期：2026-11-20
- 状态：已实施
- 范围：VM 编译期宏；tree 只做 quasiquote 支持与 `defmacro` 忽略
- 前置：M1 绑定、M2 词法闭包
- 后续：M3.5 运行时 quasiquote / 卫生宏 / `macroexpand`；M4 条件系统

## 意图

M2 让闭包可用。M3 解决 Lisp 的另一个核心能力：用户自定义语法。目标是让 `defmacro` 能接收原始 AST、在编译期求值、返回展开后的 AST，并提供 `quasiquote` 以便写宏。

M3 先做**非卫生宏**，不追求 `syntax-rules`；先让宏可以工作，再逐步加卫生。

## 目标

1. Reader 支持反引号、逗号、`,@`：
   - `` `form `` → `(quasiquote form)`
   - `,form` → `(unquote form)`
   - `,@form` → `(unquote-splicing form)`
2. tree 解释器支持 `quasiquote`/`unquote`/`unquote-splicing`，因为宏体用 tree 求值。
3. VM 编译期支持顶层 `(defmacro name (params...) body...)`：
   - 宏体是普通 MITA lambda 表达式，在编译期用 `Context` 求值；
   - 宏参数接收**未求值**的 AST；
   - 宏返回 AST，继续递归展开。
4. 宏表在文件之间、REPL 行之间持久化（`MacroEnv`）。
5. 顶层 `sada` 定义同时进入宏求值上下文，宏体可以调用 `odomu.mita` 的 helper。
6. `odomu.mita` 把 `kasi`/`nyekasi` 改成宏（保留函数定义以兼容 tree 测试）。
7. 每个新特性都有永久测试（`tests/macro_test.rs` + `tests/parse_tests.rs`）。

## 非目标

- 不做卫生宏 / `syntax-rules` / `macroexpand`。
- 不做运行时 VM quasiquote；`quasiquote` 只保证在宏体中工作。
- 初版不做 `and`/`or` 的短路宏；后续补充为 `kuzitomo`/`todo` 短路宏。
- 不做 `defmacro` 嵌套/函数内定义；只支持顶层。
- 不做宏的 docstring/元数据。

## 语义决策

### Reader

新增 token：

| 源码 | Token | 解析结果 |
|---|---|---|
| `` `x `` | Quasiquote | `(quasiquote x)` |
| `,x` | Unquote | `(unquote x)` |
| `,@x` | UnquoteSplicing | `(unquote-splicing x)` |

`'x` 保持 `(plata x)`。

### Quasiquote（tree）

- `(quasiquote template)`：
  - Atom / number / string：原样返回。
  - `(unquote x)` 在 depth 1：求值 `x`。
  - `(unquote x)` 在 depth > 1：递归处理并保留 `(unquote ...)`。
  - `(quasiquote x)`：depth + 1 递归，保留 `(quasiquote ...)`。
  - `(unquote-splicing x)` 在 depth 1、列表元素位置：求值 `x`，要求 proper list，把元素拼接到结果。
  - `(unquote-splicing x)` 在 depth > 1：保留，depth - 1。
  - 普通列表：逐元素处理；dotted tail 作为最终 cdr 处理。
- `(unquote ...)` / `(unquote-splicing ...)` 在 quasiquote 外：报错。

### 宏求值

- `defmacro` 只允许顶层；语法：
  ```lisp
  (defmacro name (params...) body...)
  ```
  多个 body 自动包成 `(in body...)`。
- 宏体存成 `(muhe formals body)` 的 `Expr`，放入 `MacroEnv.defs`。
- 展开时用 `Context::apply(name, lambda, raw_args)`：
  - `raw_args` 是宏调用中未求值的参数列表；
  - `Context` 是 tree 解释器，值就是 `Expr`，不需要 AST↔Value 转换；
  - 宏体返回 `Expr`。
- 展开发生在 `Compiler::compile_expr` 的最前面；展开结果继续走 `compile_expr`，因此可以递归展开，直到头部不是宏。
- 展开深度上限 128，超过报 `macro expansion too deep`。
- 特殊形式保留名（`plata`/`ka`/`dala`/`zido`/`in`/`movo`/`muhe`/`sama`/`sada`/`defmacro`/`quasiquote`/`unquote`/`unquote-splicing`）不能被宏覆盖。
- 宏在 operator 位置优先于同名函数；这是非卫生宏的既定行为。

### 宏上下文

- `MacroEnv` 持有：
  - `defs: HashMap<String, Rc<Expr>>`；
  - `ctx: Context`（tree 解释器，`max_stack_depth = 1000`）。
- 顶层 `(sada ...)` 在编译时也执行到 `MacroEnv.ctx`，让宏体可以调用 `odomu.mita` 的 helper。只执行 `sada`，不执行其他顶层表达式，避免编译期副作用。
- 顶层 `movo` 定义的常量不会进入宏上下文；宏 helper 请用 `sada` 定义。
- `defmacro` 在 tree 中返回 `nil`（被忽略），这样 tree 测试仍可加载 `odomu.mita`。
- `gensym` 在 tree 中可用（`gensym_<n>`），用于手动避免捕获；VM 运行时暂不提供。

### 持久化

- `compile_toplevel` 保留原签名，内部创建新的 `MacroEnv`（适合单次编译测试）。
- 新增 `compile_toplevel_shared(exprs, macros: SharedMacros)`；`main.rs` 用它让宏跨文件/REPL 行持久化。
- `Compiler` 持有 `macros: SharedMacros`；`compile_lambda` 子编译器共享同一个宏表。

### 库集成

- `odomu.mita` 末尾添加：
  ```lisp
  (defmacro kasi (cond body) `(ka ,cond ,body nye))
  (defmacro nyekasi (cond body) `(ka ,cond nye ,body))
  ```
- 保留原来的 `kasi`/`nyekasi` 函数定义，供 tree 测试和“作为值”的场景使用。
- `kuzitomo`/`todo` 初版仍是函数；后续已改为短路宏，函数定义保留给 tree/一等值。

## 方案对比

### A：tree 求值宏体 + quasiquote（选用）

- 复用现有 `Context`，AST 就是值，零转换。
- 宏 helper 可以复用 `odomu.mita` 的 `sada` 函数。
- 缺点：宏体受 tree 解释器能力限制（动态作用域、不能调用表达式头）；`quasiquote` 只在宏体中支持。

### B：VM 求值宏体 + AST↔Value 转换

- 语义统一，但需要把 AST 转成 `Value`、把结果转回 AST；宏 helper 需要 compile-time VM 的全局表；复杂度高。
- M3 不选。

### C：模板替换宏（无编译期求值）

- 简单，但无法做条件宏、递归宏、`gensym`；不是真正的 Lisp 宏。
- 不选。

## 实现轮廓

1. `src/token.rs`：新增 `Quasiquote`/`Unquote`/`UnquoteSplicing` token 与 lexer 分支。
2. `src/parser.rs`：三种前缀形式 desugar；`prefix_form(name)` helper。
3. `src/eval.rs`：`quasiquote` 特殊形式 + `eval_quasiquote`；`defmacro` 返回 nil；`unquote` 在 quasiquote 外报错。
4. `src/elementary.rs`：`gensym`（tree）。
5. `src/compiler/mod.rs`：
   - `MacroEnv`/`SharedMacros`；
   - `Compiler.macros`；
   - `compile_toplevel_shared`；
   - 顶层 `defmacro` 收集；顶层 `sada` 同步到宏上下文；
   - `compile_expr` 展开循环；
   - 宏保留名/深度限制；
   - `quasiquote`/`defmacro` 在运行时编译期的明确错误。
6. `src/main.rs`：持久化 `MacroEnv`，`load`/REPL 使用 shared 编译。
7. `odomu.mita`：`kasi`/`nyekasi` 宏。
8. `tests/parse_tests.rs` + `tests/macro_test.rs`：永久测试。
9. `README.md` / `AGENTS.md`：宏语义与限制。

## 永久测试清单

`tests/parse_tests.rs`：
1. `` `(a ,b ,@c) `` 解析为 `(quasiquote (a (unquote b) (unquote-splicing c)))`。
2. `'x` 仍解析为 `(plata x)`（回归）。

`tests/macro_test.rs`：
1. `defmacro` 常量宏不求值参数：`(ignore (gusha 1 0))` → `42`，不除零。
2. quasiquote 替换 + 宏生成 `ka`：`unless2`。
3. variadic 宏 + `,@`：`(list2 1 2 3)` → `(1 2 3)`。
4. 宏在函数体内展开：`(sada ((f (muhe (n) (twice n))))) (f 5)` → `10`。
5. 宏调用顶层 `sada` helper：`wrap` 构造展开。
6. `kasi` 宏短路：`(kasi nye (gusha unu 0))` → `nye`，不除零。
7. `nyekasi` 宏短路：`(nyekasi da (gusha unu 0))` → `nye`，不除零。
8. `kasi` 真值返回 body；`nyekasi` 假值返回 body。
9. 宏跨 REPL 行持久化（shared MacroEnv）。
10. `gensym` 两次不同（tree 宏体内）。
11. 递归宏展开深度错误：`(defmacro loop (x) \`(loop ,x))` → `macro expansion too deep`。
12. 运行时 quasiquote 在 VM 中被拒绝（明确错误），不静默算错。
13. 宏名不能覆盖 `ka`/`zido` 等特殊形式（保留名）。
14. 嵌套 quasiquote / dotted tail（基础）。

## 风险

- 宏上下文使用 tree，可能和 VM 语义漂移；测试只覆盖宏构造所需子集。
- 宏表跨文件持久化需要改 `main.rs`；`compile_toplevel` 旧签名保留，避免破坏现有测试。
- `odomu.mita` 加 `defmacro` 后，tree 测试必须忽略 `defmacro`；新增 `Context` 分支。
- 宏展开在 `compile_expr` 最前面，必须避免覆盖特殊形式；保留名列表要覆盖全部编译期特殊形式。
- 运行时 quasiquote 被拒绝是刻意限制；README 必须写清楚。

## 验收

- `cargo test` 全绿。
- `tests/macro_test.rs` 全部通过。
- 手工验证：
  - `(kasi nye (gusha unu 0))` → `nye`
  - `(defmacro twice (x) \`(celi ,x ,x)) (twice 5)` → `10`
  - 宏跨文件/REPL 行可用。
- tree 现有 `eval_tests`、`library_test` 不回归。

## 实施记录（2026-11-20）

已完成。`cargo test` 208 passed / 0 failed；`tests/macro_test.rs` 有 50 个永久测试，
`tests/parse_tests.rs` 新增 2 个 reader 测试。

实现：
- reader 支持 `` ` `` / `,` / `,@`，解析为 `quasiquote` / `unquote` / `unquote-splicing`。
- tree `eval_quasiquote` 支持 depth、嵌套、splicing、dotted tail；`gensym` 在 tree 可用。
- `MacroEnv` + `SharedMacros`；`compile_toplevel_shared` 跨文件/REPL 持久化；
  `compile_expr` 在特殊形式之前展开宏，传递原始 AST 参数。
- 顶层 `sada` 同步到宏 `Context`，宏体可以调用 `odomu.mita` helper。
- `odomu.mita` 的 `kasi`/`nyekasi`、`kuzitomo`/`todo` 改为宏（保留函数定义给 tree）；`and`/`or` 现在短路。`kuzitomo`/`todo` 使用本地递归 helper 生成嵌套 `zido`/`ka`，每个操作数只求值一次。
- 保留特殊形式不可被宏覆盖；宏展开深度上限 128；运行时 VM quasiquote 明确报错。
- 宏展开失败会重置宏求值上下文，避免失败宏的局部绑定污染后续展开；dotted-tail 的嵌套 quasiquote 保留 depth；字符串头不会被误认为特殊形式或宏。
- CLI `main.rs` 使用共享 `MacroEnv`，宏跨文件和 REPL 行可用。

已知限制：
- 非卫生宏，无 `syntax-rules` / `macroexpand`。
- 宏体由 tree 解释器求值，受 tree 能力限制；宏体不能调用其他宏。
- 顶层 `movo` 常量不进入宏上下文；宏 helper 用 `sada` 定义。
- 宏只能顶层定义；不能生成 `sada`/`defmacro`；保留特殊形式不可被宏重定义。
- 运行时 VM quasiquote 未实现；native 不支持宏。
- `(a . ,b)` 与字面列表 `(a unquote b)` 在 reader 后结构相同，quasiquote 按 dotted
  unquote 解释；需要字面 `unquote` 符号时用 `plata`/显式构造。
