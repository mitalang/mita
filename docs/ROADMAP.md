# MITA Gap Roadmap

This is the persistent list of remaining work relative to mainstream Lisp
dialects. Each phase should ship with permanent tests and, when useful, a
design note under `docs/`.

For the 2026-11-28 cross-dialect review, see
[`LISP-GAPS.md`](LISP-GAPS.md).

## Done

- [x] Type hints (`sama`) across tree/VM/native, erased at runtime
- [x] M1: `nil`/`nye` consistency, global bindings, arity checks
- [x] M2: lexical closures with snapshot upvalues, nested forwarding
- [x] M3: non-hygienic `samasada`, quasiquote, macro persistence, `gensym`
- [x] Short-circuit `kasi` / `nyekasi` / `kuzitomo` / `todo`
- [x] M4a: `upano` / `platasi` / `plataunta`, clean CLI recovery
- [x] Reader hardening: Lisp punctuation in identifiers, string escapes,
      nested block comments, hyphenated cleanup keyword
- [x] Hilichurlian keyword canonicalization; legacy English spellings removed
      (`platashato`, `zidokuzi`, `domusi`, `dalasi`, `tigadala`, `platasi`, `plataunta`,
      `upano`, `tigasada`, `movoin`, `valomovo`, `samasada`, `muhemovo`)

## Remaining, in dependency order

### R1. Source spans, stack traces, explicit errors (M4.5)

- [x] Token line/column spans; parser errors with `line:col`
- [x] VM frame stack with MITA function names and `line:col` call sites
- [x] Structured error values for core VM/builtin errors (`(error kind "message")`)
- [x] Narrow `platasi` so internal Rust panics are rethrown
- [x] Convert remaining syscall/FFI legacy panics to `RuntimeError`
- [x] `error?` / `error-kind` / `error-message` accessors and `handler-case` macro

### R2. Mutable capture and cells (M2.5)

- [x] `SETUPVAL` and `movo` on captured cells
- [x] Stateful closures, counters, grandchild mutation
- [x] Full cell-based locals: defining frame and sibling closures share cells
- [x] Snapshot tests migrated to shared-cell semantics

### R3. Modules and namespaces (M5)

- [x] `tigasada` wrapper and qualified `module/name` globals
- [x] Module-local name resolution and mutual recursion
- [x] `movoin` / `valomovo` / relative-path loading / cache
- [x] R3.5a: Module-scoped macros
- [x] R3.5b: Split `odomu.mita` into core/macros/lib modules
- [x] R3 core complete

### R4. Numeric tower

- [x] R4.1: `Value::Float(f64)` and decimal literals (`1.5`)
- [x] R4.2: mixed-type arithmetic, comparison, equality, int→float promotion
- [x] R4.3: numeric builtins accept/promote floats (`mod`, `abs`, rounding, `sqrt`, ...)
- [x] R4.4: variadic arithmetic with identity values
- [x] R4.5: bitwise `logand`/`logior`/`logxor`/`lognot`/`ash`
- [x] R4.6: checked integer arithmetic with clean `overflow` errors
- [x] R4 core complete (bignum/rational/complex deferred to a later phase)
- [x] R4.7a: exact rational numbers
- [x] R4.7b: complex numbers
- [x] R4.7c: bignum

### R5. Strings, chars, Unicode

- [x] R5.1: `Value::Char(char)` and `#\a` / `#\space` / `#\x41` literals
- [x] R5.2: Unicode-safe `string_length`, `string_ref`, `substring`
- [x] R5.3: `string=?` / `string->symbol` / `symbol->string` / `number->string`
- [x] R5.4: `format` / `display` vs `write` distinction
- [x] R5.5: string output ports
- [x] R5 core complete
- [x] R5.6: file and input ports

### R6. Containers and reflection

- [x] R6.1: vectors (`vector`, `make-vector`, ref/set, list conversions)
- [x] R6.2: hash tables (atom keys, ref/set/delete, keys/values)
- [x] R6.3: bytevectors (`#u8(...)`, ref/set, list conversions)
- [x] R6.4: structs/records (named positional fields)
- [x] R6 core complete (mutable pairs, `apply`/`eval`/`read`, libraries deferred)
- [x] R6.5: immutable pair policy (mutable state via vectors/structs/hashes)
- [x] R6.6a: `muhemovo`
- [x] R6.6b: `read`
- [x] R6.6c: `apply` / `eval`
- [x] R6.7: sequence helpers, `tigadada` sort, hash ⇄ alist conversions

### R7. Control flow and standard library

- [x] R7.1: `zidokuzi`, named let
- [x] R7.2: rest args combined with fixed params
- [x] R7.3: `domusi` loops
- [x] R7.4: `dalasi` dispatch
- [x] R7.5: filesystem write/delete/dir helpers
- [x] R7.6: environment, stdin, subprocess helpers
- [x] R7.7: TCP client
- [x] R7.8: internal defines
- [x] File write/delete/dir, environment, process spawning, stdin
- [x] Guaranteed native TCO (deep recursion tests)
- [x] R7.9a: `&kucha` optional parameters
- [x] R7.9b: `&sama` keyword parameters
- [x] R7.10: `values` list plus `zido` list/dotted destructuring
- [x] R7.11: `zidodomu` loop and `tigadomu` list macro
- [x] R7.12: `tigadala` pattern matching
- [x] R7.13a: `tigadada` sort
- [x] R7.13b: date/time primitives (`sys_unix_time`, `sys_sleep_ms`, `sys_utc_time`)
- [x] R7.13c: JSON parse/stringify
- [x] R7.13d: POSIX regex helpers
- [x] R7.14: multiple values (`values`, `call-with-values`, `values->list`)
- [x] R7.15: binder hygiene for `samasada` quasiquote templates
- [x] R7.16: Hilichurlian multiple-value binding (`zidotiga`, `zidotigakucha`, `sadatiga`)
- [x] R7.17: named restarts (`untamovodala`, `untamovo`) and `platamuhe` handler macro
- [x] R7.18: arity-dispatched lambda (`muhedala`) and cons/atom predicate fix
- [x] R7.19: integer/char `format` directives (`~d`, `~x`, `~o`, `~b`, `~c`)
- [x] R7.20: POSIX regex capture groups (`regex-captures`)
- [x] R7.21: named block / early return (`untazido`)
- [x] R7.22: Unicode normalization (`string-normalize`)
- [x] R11.8: registry search (`tiga mitosi`) and local publish (`tiga valomovo`)
- [x] R15.1: LSP hover, definition, references, and rename
- [x] R15.2: navigation across all open documents
- [x] R15.3: index closed `.mita` files from the workspace root

### R8. Runtime scalability

- [x] R8.1: temporary reuse after calls/`in`/cond/let; clean 64-register error
- [x] `odomu.mita` now fits (max function 42 registers, was 105)
- [x] R8.2: register spilling for call arguments plus result-slot reuse in nested control flow
- [x] R8.2a: non-moving cycle collector (`pupu`, `pupumani`, `DROPCELL`)
- [x] R8.2b: strong arena + non-moving mark-sweep
- [x] R8.2c: incremental tri-color marking + write barriers
- [x] R8.2d: stop-the-world parallel marker threads (`pupukuzi`)
- [x] R8.2e: background marker thread (initial snapshot implementation)
- [x] R8.2f: barrier-driven concurrent marking without final remark
- [x] Native memory model: conservative mark-sweep (`pupu`)
- [x] Benchmark smoke tests and 30s regression thresholds

### R9. Native backend parity

- [x] R9.1: variadic lambdas (fixed+rest and pure rest), runtime rest packing
- [x] TCO (covered by deep recursion tests)
- [x] R9.2: native `muhemovo`
- [x] R9.3: native `domusi`/`dalasi`
- [x] Closure environments / upvalues (boxed cells + heap env arrays)
- [x] R9.5: native FFI (`mite`/`mite_str`)
- [x] R9.6: native string builtins (length/substring/equality/conversions/display/write)
- [x] R9.7: native TCP sockets (`sys_listen`/`accept`/`connect`/`read`/`write`/`close`/`peer_addr`)
- [x] R9.9: native HTTP helpers (`sys_read_http`, `sys_http_parse_request`, `sys_http_response`, URL/CLF helpers)
- [x] R9.8: native macro expansion (`samasada`)
- [x] R9.10: native conditions (`upano`/`platasi`/`plataunta`)
- [x] R9.11: native float and char literals, promotion, equality, and printing
- [x] R9.12: native vectors (`vector`, `make-vector`, ref/set, list conversions)
- [x] R9.13: native bytevectors (`bytes`, ref/set, list conversions)
- [x] R9.14: native hash tables (`mitotiga`, ref/set/delete/keys/values)
- [x] R9.15: native structs (`make-struct`, ref/set/name/length)
- [x] R9.16: native string/file ports (`open-*`, `read-*`, `write-*`, `close-port`)
- [x] R9.17: VM FFI with 3–4 integer arguments
- [x] R9.18: ESP32-family target matrix and relocatable object output (ESP-IDF link pending)
- [x] R9.19: environment-driven ESP-IDF discovery (`MITA_IDF_PATH`/`IDF_PATH`)
- [x] R9.20: automatic ESP-IDF project generation and `idf.py` invocation
- [x] Native GC: explicit conservative mark-sweep with stack/register roots
- [x] Parity test matrix for the currently supported VM/native subset

### R10. Tooling

- [x] R10.1: `-e`, `--version`, `--help`; `-e` exits without the REPL
- [x] R10.2: call tracer (`--trace`)
- [x] R10.3: bytecode dump (`--dump-bytecode`)
- [x] R10.4: docstrings and multi-form lambda bodies
- [x] R10.5a: multi-line REPL buffering
- [x] R10.5b: REPL history (`!!`, `!n`)
- [x] R10.5c: REPL `?prefix` completion and paren diagnostics
- [x] R10.6: call-count profiler (`--profile`)
- [x] Debugger (`--debug`, `--break`, step/continue/bt)
- [x] LSP (`mita lsp`: diagnostics + completion)
- [x] Formatter (`mita dada`: reindent + whitespace normalization)
- [x] In-language test framework (`odomu/test.mita`)
- [x] Function metadata: `function?`, `function-name`, `function-arity`

### R11. Ecosystem and platform

- [x] R11.1: `MITA_PATH` import search paths and canonical import cache
- [x] R11.2: `--sandbox` capability switch for FFI/shell/fs/env/sockets
- [x] R11.3: `mita.pkg` manifest + `tiga zido` / `tiga domu`
- [x] Package registry/download/version resolution (`tiga tomo`, `mita.lock`)
- [x] R11.5: non-blocking HTTP server (`sys_wait_readable`, read timeouts)
- [x] R11.6: process-based concurrency (`sys_spawn`/`sys_waitpid`) plus async I/O
- [x] R11.7: Windows/macOS compile support; Unix-only builtins return clean `platform` errors

### R12. Standard library completion

- [x] R12.1: multi-list `sitomo`, `mosiunta`, take/drop-while, `tigadu`, `manitiga`, `tigamaplawa`
- [x] R12.2: string case/list/append and char predicates/conversions
- [x] R12.3: vector map/for-each/copy/fill/append
- [x] `odomu/seq.mita` loaded by `odomu.mita`
- [x] permanent tests in `tests/stdlib_test.rs`
- [x] full `cargo test` green (626 tests)

### R13. Hilichurlian CLI commands

- [x] `mita domu ...` runs files/expressions
- [x] `mita sada ...` native build
- [x] `mita dada ...` formatter
- [x] `mita tiga zido|tomo|domu` package init/install/run
- [x] English subcommand names removed; `lsp` keeps its protocol name
- [x] tests updated and full suite green (626 tests)

### R14. HTTPS / TLS server

- [x] Linux OpenSSL-backed TLS listener and stream sockets
- [x] `sys_tls_listen` + TLS-aware accept/read/write/close/HTTP reads
- [x] `odomu/http_tls.mita` `run_server_tls`
- [x] `examples/https_server.mita`
- [x] HTTPS integration test using a generated self-signed certificate
- [x] plain-TCP probes do not kill the TLS accept loop
- [x] native runtime TLS through dynamically loaded OpenSSL (`mita_sys_tls_listen`)
- [x] HTTPS static file server (VM and native)
- [x] full `cargo test` green (631 tests)

### R15. Package manager v2 core

- [x] v2 S-expression `mita.pkg` with identity, paths, registry, dependencies
- [x] transitive dependency resolution with one version per package
- [x] path dependencies used in place
- [x] SHA-256 package-directory checksums
- [x] v2 `mita.lock` with source, checksum, and dependency names
- [x] `index/<name>` + `packages/<name>/<version>/` registries
- [x] legacy line manifests accepted; legacy flat registries rejected
- [x] `tiga tomo` honors the lock; `tiga movo` updates it; `tiga tigasi` lists it
- [ ] `add` / `remove` / `tree` / `vendor` / `publish`
- [ ] sparse HTTP index and offline/frozen modes

## Execution rule

Do not start R(n+1) before R(n) has permanent tests and a green full suite,
unless the phase is explicitly split into a reusable slice. Commit each phase
separately.
