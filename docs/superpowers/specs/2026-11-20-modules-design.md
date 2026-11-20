# MITA 模块/命名空间设计（R3 第一刀）

- 日期：2026-11-20
- 状态：已实施（第一刀）
- 范围：VM 编译期命名空间；tree/native 不支持

## 目标

1. 顶层 `(module name body...)` 定义命名空间。
2. 模块内的 `sada`/`movo` 定义写成 `name/绑定` 全局。
3. 模块内未限定名优先解析到本模块；模块外用 `mod/name` 访问。
4. 预扫描模块定义，支持模块内互相递归。
5. 模块内全局可见/可修改。
6. 永久测试 `tests/module_test.rs`。

## 语义

- 模块名不能包含 `/`，嵌套模块不支持。
- `sada` 函数名在 `FuncObject`/stack trace 中也使用 `module/name`。
- 模块定义仍然进入同一个 VM globals 表，但键是 `module/name`；这是逻辑命名空间，不是独立表。
- 模块内 `movo` 绑定的全局名是 `module/name`；函数内修改模块全局也加前缀。
- 其他模块通过 `other/name` 调用；未限定名不会跨模块搜索。
- 模块内表达式按顶层 form 顺序编译执行；模块本身不产生运行时值。
- `defmacro` 仍是全局的；模块作用域宏留到后续。
- 没有 import/export/load path/cache；CLI 仍按文件顺序加载。

## 非目标

- 独立模块 globals 表、循环依赖解析、版本/包管理。
- tree/native 模块支持。
- 模块作用域宏。

## 实现

- `Compiler.current_module: Option<String>` + `module_defs: HashSet<String>`。
- `compile_toplevel_shared` 识别 `module`，保存/恢复模块上下文，递归编译 body。
- `module_names` 预扫描 `sada`/`movo` 名称。
- `module_global_name` 给未限定名加 `module/`。
- `compile_expr`/`compile_call`/`compile_setq`/`compile_muhe_into` 使用模块上下文。
- 子 lambda 继承模块上下文。

## 测试

`tests/module_test.rs` 8 个：
- 限定函数/值访问
- 模块内调用
- 模块内互递归
- 同名模块不冲突
- 模块全局可变
- 跨模块限定调用
- 未限定名外部不可见
- 嵌套模块拒绝

## 后续

- `import`/`export`/load path/cache
- 模块作用域宏
- 独立模块全局表、循环依赖
- 把 odomu/http/net 拆成可 import 模块
