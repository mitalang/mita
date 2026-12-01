# PROJECT KNOWLEDGE BASE

**Generated:** 2026-05-16
**Commit:** b551fcc
**Branch:** main

## OVERVIEW
MITA is a Rust LISP interpreter implementing a custom dialect with hilichurl-themed keywords (`lawa` = car, `kucha` = cdr, `upa` = cons). Derived from Rob Pike's pedagogical LISP. Rewritten from Go to Rust.

Now includes a **register-based bytecode VM** with an AST-to-bytecode compiler and **C FFI** support.

## STRUCTURE
```
.
├── Cargo.toml       # Rust project manifest (libloading dependency)
├── Cargo.lock       # Dependency lock file
├── src/             # Library source code
│   ├── lib.rs       # Library entry point (pub modules)
│   ├── main.rs      # CLI binary entry point
│   ├── token.rs     # Lexer and Token types
│   ├── parser.rs    # Parser (S-expression parser)
│   ├── expr.rs      # Expr enum (Nil, Atom, Cons)
│   ├── eval.rs      # Tree interpreter (Context, Scope, apply)
│   ├── elementary.rs # Built-in functions (lawa, kucha, celi, etc.)
│   ├── format.rs    # Conservative source formatter (`mita dada`)
│   ├── lsp.rs       # Minimal Language Server Protocol server (`mita lsp`)
│   ├── pkg.rs       # Manifest, registry install, semver resolution, lockfile
│   ├── stdlib.rs    # Embedded odomu sources (`nyaodumo` disables)
│   ├── vm/          # Register-based VM
│   │   ├── mod.rs   # VM module exports
│   │   ├── bigint.rs # Arbitrary-precision integers
│   │   ├── tls.rs   # Linux OpenSSL TLS server sockets
│   │   ├── value.rs # Value enum (Nil, Number, Float, Char, Bool, String, Symbol, Cons, Closure, Builtin)
│   │   ├── exec.rs  # VM execution loop, CallFrame, register file
│   │   ├── isa.rs   # Instruction encoding/decoding (RISC-V style)
│   │   └── builtins.rs # VM builtin functions (arithmetic, cons, FFI)
│   ├── compiler/    # AST-to-bytecode compiler
│   │   └── mod.rs   # Compiler with register allocation
│   └── backend/     # Native (MLIR/LLVM) codegen + build pipeline
│       ├── mod.rs   # Backend module exports
│       ├── mlir.rs  # MITA -> LLVM-dialect MLIR codegen
│       └── build.rs # `mita sada` pipeline (mlir-translate/llc/cc/link)
├── tests/           # Integration tests
│   ├── parse_tests.rs  # Parser unit tests
│   ├── eval_tests.rs   # Tree interpreter unit tests
│   ├── vm_tests.rs     # VM unit tests
│   ├── library_test.rs # Standard-library split tests
│   ├── vm_debug.rs     # VM debug test
│   └── ffi_test_lib.c  # C test library for FFI
├── docs/            # Documentation
│   ├── bytecode-compiler.md # Compiler design doc
│   └── language-spec.md # Formal language specification
├── examples/        # .mita sample programs
├── .github/         # CI workflows (Rust, not Go)
│   └── workflows/
│       ├── mita-test.yml # Main test workflow
│       └── rust.yml      # Rust build/test workflow
├── runtime/         # Embedded C runtime (mita_runtime.c/.h)
├── odomu.mita       # Base standard-library loader
├── odomu/           # core, macros, lib, seq, net, http*, sys, signal, test
└── AGENTS.md        # This file
```

## WHERE TO LOOK
| Task | Location | Notes |
|------|----------|-------|
| Language semantics / conformance | `docs/language-spec.md` | Normative VM behavior; native subset in §14 |
| Add built-in function (tree interpreter) | `src/elementary.rs` + `src/eval.rs` | Register in `ELEMENTARY` HashMap, implement as `Context::xxx_func` |
| Add built-in function (VM) | `src/vm/builtins.rs` | Add function + register in `register_all()` |
| Add VM opcode | `src/vm/isa.rs` + `src/vm/exec.rs` | Add encoding, decoding, and execution |
| Change lexer/tokenizer | `src/token.rs` | `TokenType` enum and `Lexer` struct |
| Modify parser/AST | `src/parser.rs` + `src/expr.rs` | `Expr` enum and `Parser` methods |
| Change evaluation logic (tree) | `src/eval.rs` | `Context::eval()`, `Context::apply()`, stack management |
| Change evaluation logic (VM) | `src/vm/exec.rs` | `VM::run()`, `enter_closure()`, `tail_call()` |
| Modify compiler | `src/compiler/mod.rs` | `compile_expr()`, `compile_call()`, register allocation |
| Modify CLI behavior | `src/main.rs` | REPL, flags, file loading, panic recovery |
| Add language examples | `examples/*.mita` | MITA source files |
| Update stdlib | `odomu.mita` (base loader), `odomu/net.mita`, `odomu/http.mita`, `odomu/sys.mita`, `odomu/signal.mita`, `odomu/test.mita` | Base library is embedded; extras are loaded explicitly |
| Add C FFI function | `src/vm/builtins.rs` | `builtin_ffi_exec()`, uses `libloading` |
| Add native codegen | `src/backend/mlir.rs` | `compile()` emits LLVM-dialect MLIR |
| Change native build pipeline | `src/backend/build.rs` | `build_files()`, `cc_for_target()`, `llc_target_args()` |
| Change C runtime | `runtime/mita_runtime.c` + `runtime/mita_runtime.h` | Embedded via `include_str!` in `build.rs` |
| Fix CI | `.github/workflows/*.yml` | Rust toolchain, compile C test lib, cross toolchain + qemu |

## CONVENTIONS
- **Library + binary**: `src/lib.rs` exports public API; `src/main.rs` is the CLI binary
- **Panic-driven errors**: `errorf()` panics with `panic_any(Error(...))`; CLI recovers via `catch_unwind`
- **MITA naming**: Built-ins use fictional language names (`celi` = +, `movo` = -, `shato` = ==)
- **Type hints**: `sama` is an erased compiler directive in `src/type_hint.rs`. Type tags are Hilichurlian machine-dialect words (`mani` number, `sadaberu` string, `da` bool, `unusi` symbol, `upa` cons, `nya` nil, `muhe` closure, `beru` builtin, `todo` any). Tree interpreter, VM, and native backend all validate them and ignore the values at runtime; the native backend currently erases them and may use them for optimization later.
- **External dependencies**: `libloading` for C FFI, `libc` for VM syscalls/signals, `unicode-normalization` for `string-normalize`
- **Platforms**: Unix-only builtins are `#[cfg(unix)]` with clean `(error "platform" ...)` stubs on Windows; core VM/tooling compiles on Linux, macOS, and Windows. CI checks macOS/Windows with `cargo check --all-targets`.
- **Expr enum**: Uses `Rc<Expr>` for shared ownership (no GC, reference counted)
- **VM Value enum**: Uses `Rc<str>`, `Rc<(Value, Value)>`, `Rc<Closure>` for shared ownership; `Value::Float(f64)` holds decimals (`TokenType::Float`); `Value::Rational(i64, i64)` holds exact normalized rationals; `Value::Complex(f64, f64)` holds complex numbers; `Value::BigInt(Rc<BigInt>)` holds arbitrary-precision integers; `Value::Char(char)` holds char literals (`TokenType::Char`, `#\a`); `Value::Values` holds multiple return values. Mixed arithmetic/comparison promotes ints to float; native supports integer/float/char/vector/bytevector/hash/struct/port values (multiple values are VM-only)
- **Register allocation**: Lambda params mapped to X18+ to avoid arg register clobbering
- **Special forms**: `muhe` (lambda), `dala` (cond), `plata` (quote), `sada` (defun), `zido` (let), `zidokuzi` (letrec), `ka` (if), `in` (progn), `movo` (setq), `sama` (type hint / declaration), `muhemovo` (funcall), `domusi` (while), `zidodomu` (do loop), `dalasi` (case), `tigadala` (pattern match), `platasi` (guard), `plataunta` (unwind-protect), `upano` (raise), `platashato`/`nyeplata`/`nyeplatatomo` (quasiquote/unquote/splicing), `samasada` (defmacro), `tigasada` (module), `movoin` (import), `valomovo` (export). Old English spellings are not keywords

## ANTI-PATTERNS (THIS PROJECT)
- **Panics for normal control flow**: Parse errors, undefined symbols, stack overflow all panic rather than return errors
- **No automated .mita tests**: Integration test runs interpreter against `.mita` files with manual comment-based assertions (`; => expected`)

## COMMANDS
```bash
# Build CLI (embeds odomu by default)
cargo build --release

# Build without the embedded standard library
cargo build --release --features nyaodumo

# Run tests
cargo test

# Run integration tests
./target/release/mita odomu.mita examples/odomu_test.mita

# Install from source
cargo install --path .

# Compile C FFI test library (for VM tests)
clang -shared -fPIC -o tests/libmita_test.so tests/ffi_test_lib.c

# Native build (MITA -> MLIR -> LLVM -> ELF), per target
./target/release/mita sada --target x86_64-unknown-linux-gnu app.mita -o app
./target/release/mita sada --target aarch64-unknown-linux-gnu app.mita -o app-arm64
./target/release/mita sada --target riscv64-unknown-linux-gnu app.mita -o app-riscv64

# Cross-build tests (requires qemu-user + cross libc/libgcc)
MITA_TEST_CROSS=1 cargo test --test native_build -- --nocapture
```

## BUILT-IN FUNCTIONS
### Tree Interpreter (src/elementary.rs)
Arithmetic: `celi` (+), `lata` (-), `kuzi` (*), `gusha` (/)
Comparison: `shato` (==), `nyeshato` (!=), `aba` (<), `unta` (>), `abashato` (<=), `untashato` (>=)
List: `lawa` (car), `kucha` (cdr), `upa` (cons)

### VM Builtins (src/vm/builtins.rs)
Same arithmetic and list functions as tree interpreter.
Plus: `mite` (C FFI) - call C functions from shared libraries
Plus system calls: `syscall`, `sys_getpid`, `sys_getppid`, `sys_getuid`, `sys_geteuid`, `sys_getgid`, `sys_getegid`, `sys_kill`, `sys_raise`, `sys_exit`, `sys_sigaction`
Plus file helpers: `sys_read_file`, `sys_file_exists`; string suffix helper: `sys_string_ends_with`
Plus rationals: `ratio`, `rational?`, `numerator`, `denominator`
Plus complex numbers: `complex`, `complex?`, `real-part`, `imag-part`, `conjugate`
Plus bignums: `bigint`, `bignum?`
Plus concurrency: `sys_spawn` (fork + run a zero-argument closure in the child), `sys_waitpid` (exit status or `128 + signal`)
Plus logging helpers: `sys_log` (raw line to stdout), `sys_peer_addr` (client IP of an accepted socket), `sys_access_log` (Common Log Format access line), `sys_time_clf` (Common Log Format timestamp), `sys_http_body_length` (HTTP response body size)

## C FFI (mite)
Syntax: `(mite "libpath.so" "func_name" arg1 arg2)`
- Loads shared library dynamically (cached per-VM)
- Calls C function with 0-2 `int64_t`/string arguments or 3-4 `int64_t` arguments
- Returns `int64_t` as MITA number
- Example: `(mite "libm.so" "pow" 2 3)` → `8`

## SYSTEM LIBRARY (odomu/sys.mita / odomu/signal.mita)
Load explicitly; neither is auto-included:

```bash
mita odomu/sys.mita odomu/signal.mita app.mita
mita sada odomu/sys.mita odomu/signal.mita app.mita -o app
```

- `odomu/sys.mita`: `getpid`, `getppid`, `getuid`, `geteuid`, `getgid`, `getegid`, `kill`, `raise_signal`
- `odomu/signal.mita`: `sigaction`
- direct builtins: `syscall` (1–7 args), `sys_exit`
- native C symbols: `mita_syscall`, `mita_getpid`, `mita_getppid`, `mita_getuid`, `mita_geteuid`, `mita_getgid`, `mita_getegid`, `mita_kill`, `mita_raise`, `mita_sys_exit`, `mita_sigaction`
- regex: `regex-captures` returns the full match plus groups (VM only)
- native FFI: `mita_ffi_int`, `mita_ffi_str` (`dlopen`/`dlsym`, 0-2 int/string args, handle cache); native linking adds `-ldl`
- native strings: `mita_string_length_chars`, `mita_substring2/3`, `mita_string_eq`, `mita_string_to_symbol`, `mita_symbol_to_string`, `mita_number_to_string`, `mita_display`, `mita_write`
- native sockets: `mita_sys_listen`, `mita_sys_accept`, `mita_sys_connect`, `mita_sys_read`, `mita_sys_write`, `mita_sys_close`, `mita_sys_peer_addr` (POSIX sockets, integer fds)
- native GC: `mita_gc_collect`, `mita_gc_count` (conservative stack/register mark-sweep; tracked strings/conses/closures/cells/envs; explicit `pupu`/`pupumani`)
- native conditions: `mita_guard`, `mita_unwind_protect`, `mita_throw` (setjmp/longjmp handler stack; runtime panics become `(error "runtime" "...")`)
- native HTTP: `mita_sys_read_http`, `mita_sys_http_parse_request`, `mita_sys_http_response`, `mita_sys_url_decode`, `mita_sys_http_body_length`, `mita_sys_time_clf`, `mita_sys_access_log`, `mita_sys_string_concat`, `mita_sys_string_ends_with`, `mita_sys_log`; predicates `mita_null`/`mita_consp`/`mita_atom`
- native TLS: `mita_sys_tls_listen`; TLS-aware accept/read/write/close/read_http; OpenSSL loaded with `dlopen`/`dlsym`
- Native `muhe` capture analysis boxes all locals in runtime cells; closure environments are heap arrays of cell pointers, so sibling and nested closures share mutations. `sada` functions receive a null environment.
- `sigaction` uses B: the handler closure runs asynchronously in signal context. VM uses a pre-built handler VM from the registration-time globals snapshot (later global changes are not visible); native calls the compiled closure directly.
- Handlers are not async-signal-safe: avoid allocation, `beru`, list/string operations. Prefer `syscall`, `sys_exit`, and simple arithmetic.
- Static file server: `examples/fileserver.mita` with `examples/public/` content; HTTP or HTTPS based on optional cert/key arguments. VM: `mita odomu/http.mita odomu/http_tls.mita examples/fileserver.mita -- 8080 examples/public`; native: `mita sada odomu/http.mita odomu/http_tls.mita examples/fileserver.mita -o fileserver`.

## CLI COMMANDS
Hilichurlian subcommands: `domu` (run files/expressions), `sada` (native
build), `dada` (formatter), `tiga zido` (package init), `tiga tomo` (install
locked dependencies), `tiga movo` (update dependencies), `tiga tigasi` (list
locked packages), `tiga mitosi` (search registry packages), `tiga valomovo`
(publish to a local registry), and `tiga domu` (package run). `lsp` keeps its
protocol name; no
English subcommand aliases.

## NATIVE BUILD (mita sada)
`mita sada --target <triple> file.mita -o out` compiles MITA to a native Linux ELF:

MITA source → MLIR (LLVM dialect, `src/backend/mlir.rs`) → `mlir-translate --mlir-to-llvmir` → `llc -O2 -filetype=obj -mtriple=<triple> -relocation-model=pic` → object. The embedded C runtime (`runtime/mita_runtime.c/.h`, `include_str!`-ed into the binary) is compiled by `clang` and linked with `ld.lld`; no `cc`/`gcc` executable is invoked.

| triple | `llc -mtriple` | compiler/linker | run on host |
|---|---|---|---|
| `x86_64-unknown-linux-gnu` | same | `clang` + `ld.lld` | native |
| `aarch64-unknown-linux-gnu` | same | `clang --target=aarch64-linux-gnu` + `ld.lld` | `qemu-aarch64 -L /usr/aarch64-linux-gnu` |
| `riscv64-unknown-linux-gnu` | same | `clang --target=riscv64-linux-gnu` + `ld.lld` | `qemu-riscv64 -L /usr/riscv64-linux-gnu` |
| `esp32` / `esp32s2` / `esp32s3` | `xtensa-esp32*-elf` | `idf.py` project or `--emit-object` | ESP-IDF |
| `esp32c2`…`esp32p4` | `riscv32-esp-elf` | `idf.py` project or `--emit-object` | ESP-IDF |

- Tool discovery: `MLIR_TRANSLATE` / `LLC` / `CLANG` / `LLD` env vars → `PATH` → `/usr/lib/llvm-*/bin/`. Unknown triples return a clear error.
- ESP-IDF paths are environment-controlled (`MITA_IDF_PATH` → `IDF_PATH`, `MITA_IDF_TOOLS_PATH` → `IDF_TOOLS_PATH`, `MITA_IDF_PY` → `<IDF_PATH>/tools/idf.py`); see `docs/esp-idf.md`.
- Cross sysroots: `/usr/aarch64-linux-gnu` and `/usr/riscv64-linux-gnu` provide headers/libs; `/usr/lib/gcc-cross/<triple>/<version>` provides crt/libgcc. No gcc executable is needed.
- riscv64: `llc` defaults to soft-float `rv64i`, but Debian's riscv64 sysroot is hard double-float (`lp64d`/`rv64imafdc`); `build.rs` adds `-mattr=+m,+a,+f,+d,+c` to `llc` and `-march=rv64imafdc -mabi=lp64d` to clang.
- PIE: generated object uses `-relocation-model=pic`; clang/lld link PIE by default.
- Last top-level expression result is auto-printed (matches CLI `load()` behavior).
- `--emit-mlir <path>` writes the MLIR; `--keep-temps` keeps intermediates.

## VM ARCHITECTURE
- **Register file**: 64 registers (X0=zero, X3=temp, X10-X17=arg regs, X18+=saved/local regs)
- **Instruction set**: RISC-V style encoding (op[31:24], rd[23:18], rs1[17:12], rs2[11:6], funct3[5:0])
- **Opcodes**: MV, LI, ADD, SUB, MUL, DIV, REM, ADDI, SEQ, SNE, SLT, SGT, SLE, SGE, CONS, CAR, CDR, LW, SW, BEQ, BNE, BLT, BGE, JAL, J, CALL, TAIL, RET, BUILTIN, SETGLOBAL, GETGLOBAL, DEFGLOBAL, MAKE_CLOSURE, GETUPVAL, SETUPVAL, LOADCELL, STORECELL, RAISE, GUARD, UNWIND_PROTECT
- **Calling convention**: Args in X10+, result in caller-specified rd, saved regs X18+ restored on return
- **Tail call optimization**: Reuses current frame for tail calls
- **Closures**: `FuncObject.upvalues` stores `Local(reg)` / `Upvalue(idx)` descriptors. `MAKE_CLOSURE` snapshots locals into `Rc<RefCell<Value>>` cells; `GETUPVAL` reads them. Named locals are stored in `CallFrame.cells`; closures share the same `Rc<RefCell<Value>>` cells. `movo` uses STORECELL or SETUPVAL, so the defining frame, sibling closures, and nested closures all see updates. Native closures use the same model with boxed i64 cell pointers and heap environment arrays; only the legacy tree interpreter lacks capturing closures.
- **GC**: `src/vm/gc.rs` keeps a strong arena of vectors/hash tables/structs/cells. `(pupu)` marks from VM roots and sweeps unmarked nodes (non-moving). `pupumovo`/`pupueleka`/`pupusada` provide incremental tri-color marking with write barriers. `pupukuzi` builds a graph snapshot and marks it on worker threads (stop-the-world). `pupudomu` starts a barrier-driven background marker over a shared graph; mutator stores shade values into it, and `pupusada` joins and sweeps without a final remark. `DROPCELL` releases out-of-scope cells.
- **Conditions**: `upano` stores a `Value` in a thread-local slot and panics with `MitaRaise`; core VM/builtin errors panic with `RuntimeError { kind, message }`. `platasi` catches only `RuntimeError`/`mita::Error`/`MitaRaise` and builds an `(error kind "message")` list for the handler; internal Rust panics are rethrown. `platasi`/`plataunta` swap out the caller frame stack to run thunks in isolation, then restore frames/registers/stack and call the handler/cleanup. `main.rs` prints caught errors and resets VM transient state.
- **Debugger**: `VM.debug` holds an optional `DebugHook`; the run loop calls `should_pause(function, file, pc, line)` before each instruction and `on_pause(DebugInfo)` when paused. `FuncObject.files` is parallel to `spans`; debug output and the debugger backtrace show `file:line:col`. The CLI `--debug`/`--break` hook implements source-line breakpoints, single-instruction stepping, stack/register/cell dumps, and stderr-based commands.
- **Source spans / stack traces**: `FuncObject.spans` is parallel to bytecode; `CallFrame.pc` tracks the current instruction. `run_top` catches an uncaught error, appends `stack_trace()` (function names + `line:col`), and re-panics. Token positions come from the lexer (`line`/`col` on `Token`).

## COMPILER
- **Register allocation**: Linear scan with temporary reuse after calls, `in` forms, cond clauses, and let/letrec bindings. Call arguments spill to frame cells at 56 registers; `ka`/`dala`/`dalasi`/`tigadala` bodies reuse result slots, and list patterns reuse the cdr source. Pathological car-nested patterns still hit a clean 64-register error
- **Param mapping**: Lambda params → X18+ (saved registers); `&kucha` optional, `&tiga` rest, `&sama` keyword params (`kw-ref`)
- **Arg evaluation**: Args evaluated before function loaded (prevents clobbering)
- **Cond compilation**: Unified result register, branch to end after each clause
- **Pattern matching**: `tigadala` compiles literal checks with `SEQ` and list patterns with `upasi`/`CAR`/`CDR`; bindings use clause-local cells dropped on success and failure
- **Tail detection**: `is_tail && !is_toplevel` determines CALL vs TAIL vs RET
- **Upvalue analysis**: `compile_lambda` builds a capture environment from the enclosing `locals`/`upvalue_names`/`capture_env`; nested lambdas forward outer bindings through `ensure_upvalue`
- **Native macros**: `Compiler::expand_toplevel` expands `samasada` definitions and macro calls for the native backend before codegen.
- **Modules**: top-level `(tigasada name ...)` sets `Compiler.current_module` and prefixes definitions with `module/`; `module_defs` provides module-local name resolution. Nested modules and module-scoped macros are not supported yet.
- **Macros**: `MacroEnv` stores `samasada` lambdas plus a tree `Context`; `compile_toplevel_shared` persists it across files/REPL. `compile_expr` expands macro calls before special forms, passing raw AST arguments. Quasiquote is evaluated by the tree interpreter; runtime VM quasiquote is rejected. `define_macro` alpha-renames binders written literally in quasiquote templates (`muhe`, `zido`, `zidokuzi`, `zidodomu`, local `sada`, `tigadala` patterns) while leaving `nyeplata`/`nyeplatatomo` regions untouched.

## LIBRARY FUNCTIONS (odomu.mita)
All library functions use Hilichurlian (丘丘语) names aligned with their meanings:

| Function | Hilichurlian | Lisp Equivalent |
|----------|-------------|-----------------|
| cadr | `lawakucha` | (car (cdr x)) |
| caddr | `lawakuchakucha` | (car (cdr (cdr x))) |
| cddr | `kuchakucha` | (cdr (cdr x)) |
| list | `tiga` | list |
| length | `tigamani` | length |
| map | `si` | map |
| filter | `valo` | filter |
| reduce | `mosi` | reduce |
| append | `tomo` | append |
| reverse | `domu` | reverse |
| assoc | `mito` | assoc |
| member | `odomu` | member |
| last | `untasi` | last |
| nth | `eleka` | nth |
| and | `kuzitomo` | and |
| or | `todo` | or |
| not | `biat` | not |
| remove | `ika` | remove |
| flatten | `tigakundala` | flatten |
| null | `nyasi` | null |
| consp | `upasi` | consp |
| atom | `unusi` | atom |
| listp | `tigasi` | listp |
| find | `mitosi` | find |
| position | `elekasi` | position |
| count | `manisi` | count |
| copy list | `sadasi` | copy-list |
| subseq | `kuchasi` | subseq |
| adjoin | `tomosi` | adjoin |
| union | `tomotomo` | union |
| intersection | `lawatomo` | intersection |
| set difference | `kundalasi` | set-difference |
| subst | `movosi` | subst |
| every | `tigatomo` | every |
| some | `tigakucha` | some |
| when | `kasi` | when |
| unless | `nyekasi` | unless |
| prog1 | `inusi` | prog1 |
| prog2 | `indu` | prog2 |
| multiple-value let | `zidotiga` | let-values |
| sequential multiple-value let | `zidotigakucha` | let*-values |
| multiple-value definition | `sadatiga` | define-values |
| body-first guard | `platamuhe` | handler-case |
| named restart | `untamovodala` / `untamovo` | restart-case / invoke-restart |
| arity-dispatched lambda | `muhedala` | case-lambda |
| named block | `untazido` | block / return-from |

## NETWORKING & WEB SERVER
- **Network library** (`odomu/net.mita`): `net_listen`, `net_accept`, `net_read`, `net_write`, `net_close`
- Non-blocking helpers: `sys_set_nonblocking`, `sys_wait_readable`, `sys_read_http_timeout`; `run_server_nonblock` uses poll + bounded request reads
- **HTTP library** (`odomu/http.mita`): `http_ok`, `http_not_found`, `url_decode`, `handle_connection`, `serve_loop`, `run_server`
- **Non-blocking HTTP** (`odomu/http_nonblock.mita`): `handle_connection_timeout`, `serve_loop_nonblock`, `run_server_nonblock`
- **HTTPS/TLS** (`odomu/http_tls.mita`, Linux): `sys_tls_listen` + `run_server_tls`; PEM cert/key paths; OpenSSL `libssl`/`libcrypto`
- **Load order**: `odomu/net.mita` → `odomu/http.mita`; load `odomu/http_nonblock.mita` for poll-based helpers and `odomu/http_tls.mita` for HTTPS
- **Web server examples**: `examples/web_server.mita`, `web_server_test.mita`, `web_server_test2.mita`, `https_server.mita`
- **VM `print` builtin**: index 15, prints values to stdout

## RECENT FIXES
- **OP_TAIL inline rewrite**: Builtin branch pops only current frame, restores saved_regs, continues at return_pc (fixes toplevel sequencing)
- **Variadic lambdas**: VM `enter_closure` builds cons list from X10..X10+argc-1 when `FuncObject.variadic=true`
- **Register file expanded**: 32 → 64 registers to support complex odomu.mita functions
- **`enter_closure` register clearing removed**: No longer clobbers caller registers (was causing nil args)
- **String lexer fixed**: quotes no longer included in `Token.text` for `TokenType::String`

## NOTES
- The CLI embeds `odomu/core.mita`, `odomu/macros.mita`, `odomu/lib.mita`, and
  `odomu/seq.mita` and loads them at startup. `cargo build --features nyaodumo`
  omits the embedded standard library.
- Directory loading scans every immediate `*.mita` file first, resolves
  `movoin` edges, loads dependencies before dependents, and rejects circular
  imports before executing anything. Independent files keep lexicographic order.
- `movoin` resolves relative to the importing file, then the CWD, then
  `MITA_PATH`; circular imports are rejected with the full chain.
- `mita.pkg` v2 is S-expression based. `tiga tomo` resolves transitive
  dependencies to one version per package, verifies SHA-256 checksums, writes a
  v2 `mita.lock`, and uses `index/<name>` + `packages/<name>/<version>/`
  registries. Legacy line manifests are accepted; legacy registries are not.
- ~~Self-hosted `riscv-builders` runner used in CI (non-standard)~~ → Now uses `ubuntu-latest`
- `odomu.mita` uses Hilichurlian names for all library functions (not English);
`odomu/seq.mita` adds `sitomo`, `mosiunta`, `tigatakekasi`, `tigadropkasi`,
`tigadu`, `manitiga`, `tigamaplawa`, `sadaberusi`, `sadaberudomu`
- `sada` is now defun (solidify); the atom/symbol concept is `unusi` (one-thing)
- `eval_condition` treats the last clause as an implicit else (returns unevaluated if no remaining clauses)
- `shato` uses structural equality via `equal_expr` (not numeric equality)
- `nil` and `nya` are treated as equal in `equal_expr` (matching Go's `isNya()` behavior)
- `kuzitomo`/`todo` are variadic via `muhe args` pattern (single atom formal captures entire arg list)
- `zido` takes a single body form; use `in` to sequence multiple body expressions
- Parenthesize lambda formals: `(muhe (x) ...)` is fixed-arity, `(muhe x ...)` is variadic
- `ELEMENTARY` uses `std::sync::OnceLock` (no unsafe code)
- VM uses `libloading` (unsafe required for `Library::new` and `Symbol::get`)
