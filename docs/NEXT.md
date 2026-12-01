# Next Slice

Earlier slices (R1, R2, R3) are tracked in `docs/ROADMAP.md`.

## R4.1 — float literal + Value::Float (complete)

- [x] `1.5` lexes as a float value.
- [x] float Display/Debug is stable.
- [x] equality and truthiness behavior documented.
- [x] permanent tests in `tests/float_test.rs`.
- [x] native backend rejects floats with a clear error.
- [x] full suite green.
- [x] commit with R4.1.

## R4.2 — mixed arithmetic and numeric comparison (complete)

- [x] `celi`/`lata`/`kuzi`/`gusha` promote to float
- [x] comparisons compare int/float numerically
- [x] mixed numeric equality; `numberp` accepts floats
- [x] VM ALU opcodes use the same promotion rules
- [x] permanent tests in `tests/float_test.rs`
- [x] full `cargo test` green, commit with R4.2

## R4.3 — numeric builtins accept floats (complete)

- [x] `abs`, `max`, `min`, rounding, `expt`, `sqrt` accept floats
- [x] `mod` on floats uses truncated `%`; zero divisor is a clean error
- [x] sign predicates accept floats; `evenp`/`oddp` stay integer-only
- [x] fixed the pre-existing `sqrt`/`random` builtin-index mismatch
- [x] permanent tests in `tests/float_test.rs`
- [x] full `cargo test` green, commit with R4.3

## R4.4 — variadic arithmetic with identity values (complete)

- [x] `celi`/`kuzi` identities and left folds
- [x] unary `lata` negation and unary `gusha` reciprocal
- [x] clean arity errors for `(lata)` and `(gusha)`
- [x] zero divisor anywhere in a fold is a clean error
- [x] mixed int/float folds use R4.2 promotion
- [x] calls accept up to 54 arguments (register-file limit); larger calls fail
      with a clean compiler error
- [x] permanent tests in `tests/float_test.rs`
- [x] full `cargo test` green, commit with R4.4

## R4.5 — bitwise operations (complete)

- [x] `logand`/`logior`/`logxor` variadic with identities `-1`/`0`/`0`
- [x] unary `lognot`
- [x] `ash` left/right arithmetic shift with >63 count handling
- [x] floats and non-numbers raise clean type errors
- [x] permanent tests in `tests/bitwise_test.rs`
- [x] full `cargo test` green, commit with R4.5

## R4.6 — integer overflow policy (complete)

- [x] checked i64 add/sub/mul/div/rem/abs/neg
- [x] overflow is a clean `overflow` runtime error
- [x] `expt` rejects non-finite/out-of-range integer results
- [x] float paths unchanged; `ash` stays explicitly wrapping
- [x] permanent tests in `tests/bitwise_test.rs`
- [x] full `cargo test` green, commit with R4.6

## R5.1 — char type and char literals (complete)

- [x] `#\a`, named chars, `#\xNN`, and arbitrary single chars
- [x] `Value::Char(char)` with stable display
- [x] char-vs-char equality; strings/numbers are not equal
- [x] chars survive quote and list construction
- [x] native rejects char literals with a clear error
- [x] permanent tests in `tests/char_test.rs`
- [x] full `cargo test` green, commit with R5.1

## R5.2 — Unicode-safe string access (complete)

- [x] `string_length` counts chars, not bytes
- [x] `string_ref` returns `Value::Char` by char index
- [x] `substring` slices by char indices, optional end
- [x] out-of-range and type/arity errors are clean
- [x] permanent tests in `tests/char_test.rs`
- [x] full `cargo test` green, commit with R5.2

## R5.3 — string/symbol conversions (complete)

- [x] variadic `string=?`
- [x] strict `string->symbol` / `symbol->string`
- [x] `number->string` with stable integer/float formatting
- [x] clean type and arity errors
- [x] permanent tests in `tests/char_test.rs`
- [x] full `cargo test` green, commit with R5.3

## R5.4 — display vs write and format (complete)

- [x] `display` writes human-readable output without a newline
- [x] `write` writes machine-readable output without a newline
- [x] `format` supports `~a`, `~s`, `~~`, `~%`
- [x] string printing now escapes quotes, backslashes, and control chars
- [x] CLI stdout tests and clean format errors
- [x] full `cargo test` green, commit with R5.4
- [x] R5 core complete; ports deferred

## R6.1 — vectors (complete)

- [x] `Value::Vector(Rc<RefCell<Vec<Value>>>)` and `#(...)` printing
- [x] `vector`, `make-vector`, `vector?`, `vector-length`
- [x] `vector-ref` / `vector-set!` with clean index errors
- [x] `vector->list` / `list->vector` with proper-list checks
- [x] structural equality for vectors
- [x] permanent tests in `tests/vector_test.rs`
- [x] full `cargo test` green, commit with R6.1

## R6.2 — hash tables (complete)

- [x] `Value::HashTable` with atom keys
- [x] `mitotiga`, `mitotigasi`, `mitotigamovo`, `mitotigamito`
- [x] `mitotigamitosi`, `mitotigaika`, `mitotigamani`
- [x] `mitotigalawa` / `mitotigakucha`
- [x] clean key/type/arity errors; identity equality
- [x] permanent tests in `tests/hash_test.rs`
- [x] full `cargo test` green, commit with R6.2

## R6.3 — bytevectors (complete)

- [x] `Value::Bytes` and `#u8(...)` printing
- [x] `bytes`, `make-bytes`, `bytes?`, `bytes-length`
- [x] `bytes-ref` / `bytes-set!` with index and 0..255 validation
- [x] `bytes->list` / `list->bytes`
- [x] structural equality
- [x] permanent tests in `tests/bytes_test.rs`
- [x] full `cargo test` green, commit with R6.3

## R6.4 — structs/records (complete)

- [x] `Value::Struct` named positional fields
- [x] `make-struct`, `struct?`, `struct-name`, `struct-length`
- [x] `struct-ref` / `struct-set!` with index checks
- [x] `#<name ...>` printing and identity equality
- [x] permanent tests in `tests/struct_test.rs`
- [x] full `cargo test` green, commit with R6.4
- [x] R6 core complete; mutable pairs and `apply`/`eval`/`read` deferred

## R7.1 — letrec and named let (complete)

- [x] `zidokuzi` allocates all cells before inits
- [x] self and mutual recursion, forward cell references
- [x] named `zido` desugars to recursive local function + call
- [x] named let tail calls reuse the frame
- [x] zero-binding named let and outer capture
- [x] permanent tests in `tests/letrec_test.rs`
- [x] full `cargo test` green, commit with R7.1

## R7.2 — fixed params plus rest (complete)

- [x] dotted formals `(a b . rest)`
- [x] pure-rest `(muhe args ...)` with minimum arity 0
- [x] `FuncObject.num_fixed` drives arity and rest packing
- [x] tail calls pack rest at `X10 + fixed`
- [x] nested closures capture the rest cell
- [x] permanent tests in `tests/arity_test.rs`
- [x] full `cargo test` green, commit with R7.2

## R7.3 — while loops (complete)

- [x] `(while test body)` special form, returns `nil`
- [x] standard `da`-only truthiness
- [x] updates enclosing `zido`/`zidokuzi` cells and globals
- [x] nested loops
- [x] clean errors from the body
- [x] permanent tests in `tests/loop_test.rs`
- [x] full `cargo test` green, commit with R7.3

## R7.4 — case dispatch (complete)

- [x] key evaluated once with datum lists
- [x] atom and quoted-literal datums
- [x] `else`, bare default expression, and no-match `nil`
- [x] clause bodies can use locals and functions
- [x] clean key-evaluation errors
- [x] permanent tests in `tests/case_test.rs`
- [x] full `cargo test` green, commit with R7.4

## R7.5 — filesystem helpers (complete)

- [x] `sys_write_file`, `sys_append_file`, `sys_delete_file`,
      `sys_rename_file`
- [x] `sys_mkdir`, `sys_is_dir`, `sys_file_size`, `sys_list_dir`
- [x] sorted directory listings and clean `io`/type/arity errors
- [x] permanent tests in `tests/file_test.rs`
- [x] full `cargo test` green, commit with R7.5

## R7.6 — environment, stdin, subprocess (complete)

- [x] `sys_getenv`, `sys_setenv`, `sys_unsetenv`
- [x] `sys_stdin_read_line` (nil at EOF)
- [x] `sys_system` returning the shell exit status
- [x] CLI stdin test and clean type/arity errors
- [x] permanent tests in `tests/os_test.rs`
- [x] full `cargo test` green, commit with R7.6

## R7.7 — TCP client (complete)

- [x] `sys_connect host port` returns a stream fd
- [x] existing `sys_read`/`sys_write`/`sys_close` work on client sockets
- [x] `net.mita` exposes `net_connect`
- [x] local echo round-trip and clean refused/type/range errors
- [x] permanent tests in `tests/net_client_test.rs`
- [x] full `cargo test` green, commit with R7.7
- [x] R7 core complete (internal defines and multiple values deferred)

## R8.1 — register reuse (complete)

- [x] reuse call argument/callee temporaries after the call
- [x] reuse `in` intermediates, cond clauses, let/letrec bindings, while bodies
- [x] 64-register exhaustion is a clean compiler error
- [x] `odomu.mita` max function drops from 105 to 42 registers
- [x] sequential forms and deep nesting regression tests
- [x] permanent tests in `tests/register_test.rs`
- [x] full `cargo test` green, commit with R8.1
- [x] R8 spilling/GC/native memory deferred

## R10.1 — CLI flags (complete)

- [x] `--help`/`-h` usage summary, exit 0
- [x] `--version`/`-V` prints `mita <version>`
- [x] repeatable `-e <expr>` interleaved with files
- [x] `-e` mode exits without entering the REPL
- [x] clean parse/runtime failures exit non-zero
- [x] permanent tests in `tests/cli_test.rs`
- [x] full `cargo test` green, commit with R10.1

## R10.2 — call tracer (complete)

- [x] `VM.trace_calls` and `--trace`/`-trace`
- [x] indented closure entry/return lines on stderr
- [x] tail calls print the new entry; tail builtins print the caller return
- [x] stdout and program results unchanged
- [x] permanent tests in `tests/trace_test.rs`
- [x] full `cargo test` green, commit with R10.2
- [x] docstrings implemented; LSP and formatter completed in later R10 slices

## R11.1 — import load paths (complete)

- [x] imports resolve from the CWD first, then `MITA_PATH`
- [x] colon-separated search directories; empty entries ignored
- [x] cache keyed by canonical path (relative/absolute duplicates compile once)
- [x] missing imports list the searched paths
- [x] CLI search-path/CWD-priority/cache tests
- [x] full `cargo test` green, commit with R11.1

## R11.2 — sandbox mode (complete)

- [x] `--sandbox` blocks FFI, shell, filesystem, env writes, sockets, signals
- [x] blocked calls raise a clean `sandbox` error naming the builtin
- [x] pure language/arithmetic/container features keep working
- [x] non-sandbox behavior is unchanged
- [x] permanent tests in `tests/sandbox_test.rs`
- [x] full `cargo test` green, commit with R11.2

## R11.3 — minimal package runner (complete)

- [x] `mita tiga zido [dir]` creates `mita.pkg` + `main.mita` and refuses overwrite
- [x] `mita tiga domu [dir]` reads `path`/`main` directives
- [x] manifest paths are prepended to `MITA_PATH`
- [x] default `main.mita`; exits after the program
- [x] clean errors for missing manifest/main, bad directives, unknown subcommands
- [x] permanent tests in `tests/pkg_test.rs`
- [x] full `cargo test` green, commit with R11.3

## R7.8 — internal defines (complete)

- [x] `(in (sada ...) body...)` defines local functions for the remaining forms
- [x] recursion, mutual recursion, outer capture, and shadowing
- [x] definitions may appear after prior body expressions
- [x] definitions do not leak outside the `in` scope
- [x] bare `sada` in a lambda/branch body is a clean error
- [x] permanent tests in `tests/internal_define_test.rs`
- [x] full `cargo test` green, commit with R7.8

## R6.6a — muhemovo (complete)

- [x] `(muhemovo f arg ...)` evaluates target then arguments
- [x] closures, builtin values, and global functions are callable
- [x] tail-position muhemovo reuses the frame
- [x] left-to-right evaluation and clean type/arity/limit errors
- [x] permanent tests in `tests/muhemovo_test.rs`
- [x] full `cargo test` green, commit with R6.6a

## R6.6b — read (complete)

- [x] atoms, numbers, floats, strings, chars, symbols, booleans, nil
- [x] lists, dotted pairs, and `plata` quote unwrapping
- [x] empty/comment-only input returns nil; trailing data ignored
- [x] clean parse/type/arity errors
- [x] permanent tests in `tests/read_test.rs`
- [x] full `cargo test` green, commit with R6.6b

## R10.3 — bytecode dump (complete)

- [x] `--dump-bytecode` prints top-level and nested closure disassembly
- [x] output goes to stdout before execution; results are unchanged
- [x] works with files and `-e`; no output without the flag
- [x] permanent tests in `tests/dump_test.rs`
- [x] full `cargo test` green, commit with R10.3

## R3.5a — module-scoped macros (complete)

- [x] module `samasada` definitions are keyed as `module/name`
- [x] unqualified calls prefer the current module, then global macros
- [x] same short name in different modules does not collide
- [x] qualified `module/name` macro calls work outside and across modules
- [x] global macros still work inside modules
- [x] permanent tests in `tests/module_macro_test.rs`
- [x] full `cargo test` green, commit with R3.5a

## R5.5 — string output ports (complete)

- [x] `open-output-string`, `port?`, `close-port`
- [x] `write-to`, `display-to`, `write-string`, `get-output-string`
- [x] `#<output-string>` printing and identity equality
- [x] closed-port writes raise clean `port` errors; buffers stay readable
- [x] permanent tests in `tests/port_test.rs`
- [x] full `cargo test` green, commit with R5.5

## R10.4 — docstrings and multi-form bodies (complete)

- [x] leading string + more body forms becomes a docstring
- [x] multiple body forms evaluate in order (implicit `in`)
- [x] `function-doc` returns the docstring or nil
- [x] lone string bodies remain normal results
- [x] native rejects multi-form bodies with a clear error
- [x] permanent tests in `tests/docstring_test.rs`
- [x] full `cargo test` green, commit with R10.4

## R9.1 — native variadic lambdas (complete)

- [x] fixed params plus dotted rest and pure-rest formals
- [x] C runtime `mita_rest_list` packing
- [x] closure metadata carries a variadic flag; dynamic calls check min arity
- [x] direct calls to known variadic functions allow extra arguments
- [x] MLIR symbol sanitization for hyphenated function names
- [x] native rest/recursion/dynamic/too-few tests; all native tests green
- [x] full `cargo test` green, commit with R9.1

## R9.2 — native muhemovo (complete)

- [x] `(muhemovo f arg ...)` evaluates the target first, then arguments
- [x] calls through `mita_call`, including variadic closures
- [x] works for lambdas, `sada` functions, and function arguments
- [x] native fixed/variadic tests all stay green
- [x] permanent tests in `tests/native_build.rs`
- [x] full `cargo test` green, commit with R9.2
- [x] R9 closure environments and native `domusi`/`dalasi` remain deferred

## Keyword canonicalization (complete)

- [x] canonical Hilichurlian names for all remaining English keywords
- [x] legacy English spellings are no longer keywords or aliases
- [x] parser quasiquote sugar emits `platashato`/`nyeplata`/`nyeplatatomo`
- [x] VM compiler and tree evaluator dispatch directly on canonical names
- [x] permanent tests in `tests/keywords_test.rs`
- [x] full `cargo test` green (460 tests)

## R1 cleanup (complete)

- [x] syscall/FFI panics converted to `RuntimeError`
- [x] `error?` / `error-kind` / `error-message`
- [x] `handler-case` macro in `odomu.mita`
- [x] guards can catch syscall/FFI failures
- [x] full `cargo test` green (463 tests)

## R7.11 — do/for loops (complete)

- [x] `zidodomu` C-style loop with termination test
- [x] parallel step expressions using previous iteration values
- [x] optional result expressions; no result returns nil
- [x] `tigadomu` list-iteration macro in `odomu.mita`
- [x] permanent tests in `tests/loop_test.rs`
- [x] full `cargo test` green (466 tests)

## R10 metadata (complete)

- [x] `function?`, `function-name`, `function-arity`
- [x] closures report names/arities; builtins report nil
- [x] metadata tests in `tests/docstring_test.rs`
- [x] full `cargo test` green

## R5.6 — file and input ports (complete)

- [x] `open-input-string`, `open-input-file`, `open-output-file`
- [x] `read-line` and Unicode-aware `read-char`
- [x] string/file output through `write-to`/`display-to`/`write-string`
- [x] closed-port and type errors
- [x] permanent tests in `tests/port_test.rs`
- [x] full `cargo test` green (472 tests)

## R6.7/R7.13a — sequence and hash libraries (complete)

- [x] `tigadada` merge sort with optional comparator
- [x] `tigadomu` list iteration macro
- [x] `mitotigatiga` hash → alist and `tigamito` alist → hash
- [x] sort/hash conversion tests in `tests/odomu_extra_test.rs`
- [x] full `cargo test` green (475 tests)

## R10.5a — multi-line REPL (complete)

- [x] buffer forms until parens/strings/block comments balance
- [x] continuation prompt
- [x] parens in strings and comments are ignored
- [x] permanent tests in `tests/repl_test.rs`
- [x] full `cargo test` green (479 tests)

## R6.6c — apply / eval (complete)

- [x] `VM::call_value` runs closures with isolated frames/registers
- [x] `apply` accepts builtins, closures, leading args, and a final list
- [x] `eval` compiles a datum and shares VM globals
- [x] error propagation through `platasi` and state restoration
- [x] permanent tests in `tests/apply_eval_test.rs`
- [x] full `cargo test` green (484 tests)

## R6.5 — immutable pair policy (complete)

- [x] cons pairs are read-only; no `set-car!`/`set-cdr!`
- [x] mutable state uses vectors, structs, or hash tables
- [x] structural pair equality remains
- [x] regression tests in `tests/immutable_pair_test.rs`
- [x] full `cargo test` green

## R10 test framework (complete)

- [x] `test.mita` with `mitodada` assertions and `dadasada` runner
- [x] pass/fail counts and readable assertion values
- [x] runtime errors counted as failures
- [x] permanent tests in `tests/test_framework_test.rs`
- [x] full `cargo test` green (489 tests)

## R7.9a — &kucha optional parameters (complete)

- [x] `&kucha` marks optional parameters; missing values bind to nil
- [x] optional parameters combine with dotted rest and `&tiga`
- [x] arity range checks (`required` to `required + optional`)
- [x] permanent tests in `tests/arity_test.rs`
- [x] full `cargo test` green (492 tests)

## R7.10 — multiple values and destructuring (complete)

- [x] `(values ...)` returns true multiple values
- [x] `zido` accepts list and dotted binding patterns
- [x] nested patterns and missing elements (`nil`)
- [x] destructured variables are shared cells
- [x] permanent tests in `tests/destructure_test.rs`
- [x] full `cargo test` green (496 tests)

## R7.13b — date/time primitives (complete)

- [x] `sys_unix_time`, `sys_unix_time_ms`, `sys_sleep_ms`
- [x] `sys_utc_time` returns `#(year month day hour minute second)`
- [x] range/type/arity errors
- [x] permanent tests in `tests/os_test.rs`
- [x] full `cargo test` green (498 tests)

## R7.13c — JSON (complete)

- [x] `json-parse` with objects, arrays, primitives, escapes, surrogates
- [x] `json-stringify` with vectors/lists/hash tables/strings
- [x] clean json/type/arity errors
- [x] permanent tests in `tests/json_test.rs`
- [x] full `cargo test` green (502 tests)

## R7.13d — regex (complete)

- [x] `regex-match?`, `regex-find`, `regex-replace`, `regex-split`
- [x] POSIX ERE via libc `regcomp`/`regexec`
- [x] clean regex/type/arity errors
- [x] permanent tests in `tests/regex_test.rs`
- [x] full `cargo test` green (505 tests)

## R9 parity matrix (complete for supported subset)

- [x] VM/native output parity for arithmetic, lists, recursion, variadic
      closures, and `muhemovo`
- [x] native build/run harness with tool discovery
- [x] permanent tests in `tests/parity_test.rs`
- [x] full `cargo test` green (507 tests)

## R8 benchmarks (complete)

- [x] 100k loop and recursive fib smoke benchmarks
- [x] 30-second regression thresholds
- [x] permanent tests in `tests/benchmark_test.rs`
- [x] full `cargo test` green (509 tests)

## R10.5b — REPL history (complete)

- [x] `!!` repeats the last submitted form
- [x] `!n` repeats entry `n`
- [x] multi-line forms are stored and replayed as a unit
- [x] missing history is reported without exiting
- [x] permanent tests in `tests/repl_test.rs`
- [x] full `cargo test` green (512 tests)

## R10.6 — profiler (complete)

- [x] `--profile` counts closure calls
- [x] counts calls through `muhemovo`, `apply`, and tail calls
- [x] sorted stderr summary; no-call message
- [x] permanent tests in `tests/profile_test.rs`
- [x] full `cargo test` green (515 tests)

## R9.3 — native domusi/dalasi (complete)

- [x] native `domusi` loop codegen
- [x] native `dalasi` literal dispatch with datum lists and else
- [x] parity matrix covers both
- [x] permanent tests in `tests/native_build.rs` and `tests/parity_test.rs`
- [x] full `cargo test` green

## R3.5b — split odomu (complete)

- [x] `odomu/core.mita`, `odomu/macros.mita`, `odomu/lib.mita`
- [x] `odomu.mita` loads them in dependency order
- [x] tree evaluator supports `movoin` (with import cache)
- [x] imported `sada` forms populate the macro tree context
- [x] naming/library tests scan all odomu files
- [x] full `cargo test` green (516 tests)

## R8.2a — cycle collector (complete)

- [x] tracked vectors, hash tables, structs, and cells
- [x] mark from VM registers/frames/cells/globals/stack
- [x] clear unreachable cycle children; non-moving and FFI-safe
- [x] `DROPCELL` releases out-of-scope cells; top-level temps are cleared
- [x] `pupu` / `pupumani` builtins
- [x] permanent tests in `tests/gc_test.rs`
- [x] full `cargo test` green (521 tests)

## R8.2b/c — arena and incremental tri-color (complete)

- [x] strong arena keeps tracked containers/cells until sweep
- [x] `(pupu)` marks VM roots and sweeps all unmarked tracked nodes
- [x] `(pupumovo)` / `(pupueleka n)` / `(pupusada)` incremental marking
- [x] write barriers on vector/hash/struct/cell/global stores
- [x] new allocations during marking are shaded
- [x] permanent tests in `tests/gc_test.rs` and `tests/gc_incremental_test.rs`
- [x] full `cargo test` green (524 tests)
- [ ] R8.2d: run marker work on parallel threads

## R8.2d — parallel marker threads (complete)

- [x] `(pupukuzi [threads])` snapshot marking
- [x] worker threads mark an address graph with atomic flags
- [x] main thread sweeps the arena
- [x] live values and cycles covered by tests
- [x] full `cargo test` green (527 tests)
- [ ] R8.2e: mutator-concurrent marking on a threaded runtime

## R8.2e — background marker (complete)

- [x] `(pupudomu)` starts a background marker over a graph snapshot
- [x] mutator continues while the snapshot is marked
- [x] `(pupusada)` joins and performs a final remark before sweeping
- [x] cycles/live-value tests in `tests/gc_background_test.rs`
- [x] full `cargo test` green (530 tests)
- [ ] R8.2f: fully barrier-driven concurrent marking without final remark

## R8.2f — barrier-driven concurrent marking (complete)

- [x] shared graph with a background marker thread
- [x] write barriers add/shade new values directly into the graph
- [x] allocations during marking are shaded on registration
- [x] `pupusada` joins and sweeps without a final remark
- [x] cons construction shades its children
- [x] thread-local background state avoids cross-VM interference
- [x] permanent tests in `tests/gc_concurrent_test.rs`
- [x] full `cargo test` green (534 tests)

## R7.9b — &sama keyword parameters (complete)

- [x] `(muhe (a &sama b c) ...)` keyword formals
- [x] callers pass `&b value` pairs, in any order
- [x] missing keywords bind to nil; unknown keys are ignored
- [x] combines with `&kucha` optional parameters
- [x] keyword cells support `movo`
- [x] `kw-ref` runtime lookup and clean keyword-list errors
- [x] permanent tests in `tests/arity_test.rs`
- [x] full `cargo test` green (537 tests)

## R7.12 — tigadala pattern matching (complete)

- [x] literal atoms, strings, chars, floats, booleans, and nil patterns
- [x] `_` wildcard and bare-symbol variable bindings
- [x] `(? name [subpattern])` named patterns
- [x] recursive list and dotted patterns
- [x] quoted literals via `(plata datum)`
- [x] `else`, bare default expressions, and `(plata ...)` default clauses
- [x] key evaluated once; no match returns nil
- [x] clause-local bindings shadow and restore outer locals
- [x] pattern bindings can be captured by closures
- [x] clause bodies compile in tail position
- [x] single-keyword name `tigadala` (no English alias)
- [x] permanent tests in `tests/match_test.rs`
- [x] full `cargo test` green (549 tests)

## R8.2 — register spilling and branch reuse (complete)

- [x] evaluated call arguments spill to frame cells at 56 registers
- [x] spilled cells are dropped after the call and act as GC roots while live
- [x] mixed register/cell arguments normalize before materializing into `X10+`
- [x] calls with 54 arguments and nested side effects keep values and order
- [x] `ka` compiles both branches into a reserved result register
- [x] `dala`, `dalasi`, and `tigadala` bodies reuse their result register
- [x] flat list patterns reuse the source register for the cdr
- [x] deep calls, `ka`, `dala`, `dalasi`, and `tigadala` compile at 300 levels
- [x] pathological car-nested patterns still fail with the clean 64-register error
- [x] permanent tests in `tests/register_test.rs`
- [x] full `cargo test` green (555 tests)

## R10 — source formatter (complete)

- [x] `mita dada` reads stdin or files and writes formatted source
- [x] `--check` reports files that differ and exits 1
- [x] `-w`/`--write` rewrites one or more files in place
- [x] two-space indentation by parenthesis depth
- [x] top-level forms are separated onto their own lines
- [x] strings, char literals, line comments, and nested block comments are preserved
- [x] scanner errors for unterminated strings/block comments
- [x] idempotent formatting; formatted sources still parse and run
- [x] permanent tests in `tests/fmt_test.rs`
- [x] full `cargo test` green (566 tests)

## R9.4 — native closure environments (complete)

- [x] every native parameter, rest binding, and `zido` binding is boxed in a mutable cell
- [x] lambdas capture free enclosing locals into a heap environment array
- [x] captured cells are shared by the defining frame, sibling closures, and nested closures
- [x] `movo` on a captured binding updates the shared cell
- [x] `sada` functions and non-capturing lambdas keep empty environments
- [x] native `mita_call` passes the closure environment to the compiled function
- [x] parity tests cover simple capture, let capture, nested capture, and mutation
- [x] permanent tests in `tests/native_build.rs` and `tests/parity_test.rs`
- [x] full `cargo test` green (567 tests)

## R10 — completion, paren matching, and LSP (complete)

- [x] REPL `?prefix` completes keywords and builtins
- [x] unmatched `)` is reported with `line:col` and the buffer is discarded
- [x] unclosed `(` at EOF is reported instead of running broken input
- [x] `mita lsp` implements JSON-RPC framing over stdio
- [x] initialize/shutdown/exit lifecycle and unknown-method errors
- [x] full document open/change/close sync
- [x] structural diagnostics for unbalanced parens and unterminated literals
- [x] parser diagnostics with LSP ranges
- [x] completion items filtered by the current token prefix
- [x] permanent tests in `tests/repl_test.rs` and `tests/lsp_test.rs`
- [x] full `cargo test` green (576 tests)

## R10 — bytecode debugger (complete)

- [x] `VM.debug` hook called before each instruction
- [x] source-line breakpoints via `--break <line>`
- [x] entry pause, single-instruction `step`, and `continue`
- [x] stack trace, registers, cells, and current disassembly on pause
- [x] debug pauses and backtraces include `file:line:col`, including imports
- [x] interactive `b`/`d` breakpoint commands and `bt`/`i`/`h`/`q`
- [x] debug prompt and output use stderr so program stdout is unchanged
- [x] clean errors for missing/invalid breakpoint arguments
- [x] permanent tests in `tests/debug_test.rs`
- [x] full `cargo test` green (581 tests)

## R11.4 — package registry, download, and version resolution (complete)

- [x] manifest `registry <dir-or-url>` and `dep <name> <requirement>` directives
- [x] semver parsing and `*`/exact/`=`/`^`/`~`/`<`/`<=`/`>`/`>=` requirements
- [x] highest matching version resolution with available-version errors
- [x] local/mounted registry directories
- [x] `http(s)://` and `file://` registry tarballs downloaded with curl and
      extracted with tar into a cache
- [x] packages copied to `.mita/packages/<name>/<version>`
- [x] generated `mita.lock`; `tiga domu` adds locked package paths to `MITA_PATH`
- [x] `tiga domu` refuses to run with uninstalled dependencies
- [x] permanent tests in `src/pkg.rs` and `tests/pkg_test.rs`
- [x] full `cargo test` green (587 tests)

## R11.5 — non-blocking HTTP server (complete)

- [x] `sys_set_nonblocking` toggles listener/stream non-blocking mode
- [x] `sys_wait_readable` polls a socket with a timeout
- [x] `sys_read_http_timeout` bounds request reads and honors Content-Length
- [x] `sys_accept` returns -1 instead of erroring on `EAGAIN`
- [x] `handle_connection_timeout`, `serve_loop_nonblock`, and
      `run_server_nonblock` in `http_nonblock.mita`
- [x] idle/slow clients are closed instead of blocking the accept loop
- [x] `examples/nonblock_server.mita`
- [x] permanent tests in `tests/http_nonblock_test.rs`
- [x] full `cargo test` green (589 tests)

## R9.5 — native FFI (complete)

- [x] runtime `mita_ffi_int` / `mita_ffi_str` using `dlopen`/`dlsym`
- [x] 0-2 C arguments with int/string combinations
- [x] string results wrapped as MITA strings; null becomes nil
- [x] shared-library handles cached by path
- [x] VM `mite_str` accepts two C arguments to match native
- [x] native link adds `-ldl`
- [x] tests cover 0/1/2 args, string arguments, and string results
- [x] permanent tests in `tests/vm_tests.rs` and `tests/native_build.rs`
- [x] full `cargo test` green (590 tests)

## R9.6 — native string builtins (complete)

- [x] `string_length` counts Unicode scalar values
- [x] `substring` with optional end index
- [x] variadic `string=?`
- [x] `string->symbol`, `symbol->string`, `number->string`
- [x] `display` and `write` (no trailing newline, display leaves strings unquoted)
- [x] parity tests for string length, substring, equality, and conversions
- [x] native output tests for display/write
- [x] full `cargo test` green (591 tests)

## R9.7 — native TCP sockets (complete)

- [x] `sys_listen` (1/2 args), `sys_accept`, `sys_connect`
- [x] `sys_read`, `sys_write`, `sys_close`, `sys_peer_addr`
- [x] IPv4/IPv6 via `getaddrinfo`; `SO_REUSEADDR`; numeric peer addresses
- [x] file descriptors are plain integers, matching `net.mita`
- [x] native server integration test accepts, reads, writes, and reports peers
- [x] full `cargo test` green (592 tests)

## R9.8 — native macro expansion (complete)

- [x] reusable AST macro expander in `Compiler::expand_toplevel`
- [x] top-level `samasada` definitions are removed after registration
- [x] macro calls expand recursively with a depth limit
- [x] quote forms are not traversed; generated `sada`/`in`/control forms work
- [x] native backend expands macros before collecting functions
- [x] native and VM parity for a simple macro
- [x] permanent tests in `tests/native_build.rs` and `tests/parity_test.rs`
- [x] full `cargo test` green (593 tests)

## R9.9 — native HTTP helpers (complete)

- [x] `sys_read_http` reads headers plus Content-Length body
- [x] `sys_http_parse_request` builds `(method path query version headers body)`
- [x] `sys_http_response` with status text, Date, Content-Type, and length
- [x] `sys_url_decode`, `sys_http_body_length`, `sys_time_clf`, `sys_access_log`
- [x] `sys_string_concat`, `sys_string_ends_with`, `sys_log`
- [x] native `nyasi`/`upasi`/`unusi` predicates
- [x] native HTTP server integration test with query parsing and content type
- [x] parity tests for URL decoding, string suffix, body length, and request parsing
- [x] full `cargo test` green (594 tests)

## R9.10 — native conditions (complete)

- [x] runtime handler stack with `setjmp`/`longjmp`
- [x] `upano` raises arbitrary MITA values
- [x] `platasi` catches raised values and runtime panics
- [x] `plataunta` runs cleanup on success and failure; cleanup errors override
- [x] runtime errors become `(error "runtime" "message")`
- [x] nested guards and cleanup thunks share captured cells
- [x] native and VM parity for explicit raise/cleanup
- [x] native tests cover success, raise, runtime error, and cleanup ordering
- [x] full `cargo test` green (595 tests)

## Native memory model and GC (complete)

- [x] tracked heap objects for strings/symbols, conses, closures, cells, and environments
- [x] conservative roots from the C stack, saved registers, and the active handler value
- [x] precise traversal of cons/cell/closure/env fields
- [x] explicit `(pupu)` collection and `(pupumani)` live count
- [x] live closures, captured cells, and values survive collection
- [x] allocation loop test proves unreachable conses are reclaimed
- [x] permanent tests in `tests/native_build.rs`
- [x] full `cargo test` green (597 tests)

## R4.7a — exact rational numbers (complete)

- [x] `Value::Rational(i64, i64)` normalized with positive denominator
- [x] `ratio`, `rational?`, `numerator`, `denominator` builtins
- [x] rational +, -, *, / with checked i128 intermediates
- [x] mixed rational/int promotion; rational/float promotes to float
- [x] numeric equality, ordering, sign predicates, `numberp`, `number->string`
- [x] rational hash-table keys and list/quote display
- [x] clean zero-denominator, type, arity, mod, and overflow errors
- [x] permanent tests in `tests/rational_test.rs`
- [x] full `cargo test` green (603 tests)

## R4.7b — complex numbers (complete)

- [x] `Value::Complex(f64, f64)`
- [x] `complex`, `complex?`, `real-part`, `imag-part`, `conjugate` builtins
- [x] complex +, -, *, / with mixed int/rational/float promotion
- [x] numeric equality, `numberp`, `abs`, `zerop`, `number->string`
- [x] complex hash-table keys and list/display formatting
- [x] clean complex division-by-zero, mod, sqrt, expt, and rounding errors
- [x] permanent tests in `tests/complex_test.rs`
- [x] full `cargo test` green (608 tests)

## R4.7c — bignum (complete)

- [x] base-1e9 arbitrary-precision signed integers in `src/vm/bigint.rs`
- [x] `Value::BigInt(Rc<BigInt>)`
- [x] `bigint` (string/int) and `bignum?` builtins
- [x] exact add/sub/mul/div/rem and `expt`
- [x] exact comparisons with ints/bignums and lossy float promotion for mixed rational/float operands
- [x] `abs`, `mod`, `number->string`, hash keys, and list/display formatting
- [x] clean parse, arity, type, exponent, and division-by-zero errors
- [x] permanent tests in `src/vm/bigint.rs` and `tests/bignum_test.rs`
- [x] full `cargo test` green (616 tests)

## R11.6 — process-based concurrency (complete)

- [x] `sys_spawn` forks the current VM and runs a zero-argument closure in the child
- [x] child exit status is the closure's numeric result (0 for nil, 1 for false)
- [x] `sys_waitpid` returns exit codes (or `128 + signal` for signalled children)
- [x] `-1` for missing/invalid children
- [x] spawn/waitpid are blocked by `--sandbox`
- [x] parallel child tasks overlap their sleeps
- [x] permanent tests in `tests/concurrency_test.rs`
- [x] full `cargo test` green (620 tests)

## R11.7 — Windows/macOS compile support (complete)

- [x] `cargo check --target x86_64-pc-windows-gnu --all-targets`
- [x] `cargo check --target x86_64-apple-darwin --all-targets`
- [x] CI matrix checks macOS and Windows with `cargo check --all-targets`
- [x] pure-Rust UTC/CLF date formatting removes libc time dependencies
- [x] Unix-only builtins are cfg-gated: `syscall`, uid/gid/ppid, signals,
      `sys_spawn`/`sys_waitpid`, poll timeouts, and POSIX regex
- [x] non-Unix builds register clean `platform` stubs for those builtins
- [x] core VM, compiler, files, strings, JSON, sockets, HTTP, packages, LSP,
      formatter, debugger, and GC compile on all three platforms
- [x] full Linux `cargo test` green (620 tests)

## R12 — standard library completion (complete)

### R12.1 — sequence and functional helpers

- [x] `sitomo`: map over one or more lists
- [x] `mosiunta`: right fold
- [x] `tigatakekasi` / `tigadropkasi`: take/drop while
- [x] `tigadu`: zip two lists
- [x] `manitiga`: half-open numeric range with step
- [x] `tigamaplawa`: map and keep non-nil results
- [x] `odomu/seq.mita` loaded after `odomu/lib.mita`

### R12.2 — string and character helpers

- [x] `string-upcase`, `string-downcase`
- [x] `string->list`, `list->string`, `string-append`
- [x] `char?`, `char->integer`, `integer->char`
- [x] alphabetic/numeric/whitespace/upper/lower predicates
- [x] `char-upcase`, `char-downcase`
- [x] `sadaberusi`, `sadaberudomu` library helpers

### R12.3 — vector helpers

- [x] `vector-map`, `vector-for-each`
- [x] `vector-copy`, `vector-fill!`, `vector-append`

- [x] permanent tests in `tests/stdlib_test.rs`
- [x] full `cargo test` green (626 tests)

## R13 — Hilichurlian CLI commands (complete)

- [x] `mita domu [options] [file ...]` runs files/expressions
- [x] `mita sada ...` is the native-build subcommand
- [x] `mita dada ...` is the formatter
- [x] `mita tiga zido|tomo|domu` handles package init/install/run
- [x] old English subcommands are removed (no aliases)
- [x] `lsp` remains the protocol name
- [x] `mita --help` documents the new names
- [x] tests cover `domu`, `sada`, `dada`, and `tiga`
- [x] full `cargo test` green (626 tests)

## R14 — HTTPS / TLS server (complete)

- [x] `sys_tls_listen(port host cert key)` loads PEM cert/key through OpenSSL
- [x] TLS-aware `sys_accept`, `sys_read`, `sys_write`, `sys_close`,
      `sys_peer_addr`, and `sys_read_http`
- [x] `http_tls.mita` provides `run_server_tls`
- [x] `examples/https_server.mita`
- [x] failed TLS handshakes return -1 instead of killing the accept loop
- [x] integration test with `openssl req` and `curl -k`
- [x] Linux links `libssl`/`libcrypto`; other platforms get a clean error
- [x] native TLS sockets: `mita_sys_tls_listen` + TLS-aware accept/read/write/close/read_http
- [x] OpenSSL is loaded with `dlopen`, so native builds need no TLS link flags
- [x] native `https_server.mita` integration test
- [x] `fileserver.mita` switches to HTTPS when cert/key args are supplied
- [x] VM and native HTTPS fileserver tests
- [x] full `cargo test` green (631 tests)

## Deferred (documented, not blockers for this session)

- None.

## R7.16 — Hilichurlian multiple-value binding (complete)

- [x] `zidotiga` — parallel multiple-value binding (`let-values`)
- [x] `zidotigakucha` — sequential multiple-value binding (`let*-values`)
- [x] `sadatiga` — top-level multiple-value definition (`define-values`)
- [x] English `receive` macro removed; generated temporaries use `gensym`
- [x] permanent tests in `tests/values_test.rs`

## R7.17 — named restarts (complete)

- [x] `untamovodala` establishes named restart clauses with arguments and `else`
- [x] `untamovo` invokes the nearest matching restart
- [x] `handler-case` renamed to `platamuhe`
- [x] permanent tests in `tests/condition_test.rs`

## R7.18 — arity-dispatched lambda (complete)

- [x] `muhedala` (`case-lambda`) with fixed, dotted, and rest clauses
- [x] fix `upasi` to return false for atoms in the tree interpreter and VM
- [x] permanent tests in `tests/arity_test.rs`, `tests/stdlib_test.rs`, and
      `tests/eval_tests.rs`

## R7.19 — format directives (complete)

- [x] `~d`, `~x`, `~o`, `~b` integer formatting
- [x] `~c` character formatting
- [x] tests for directives and type errors

## R7.20 — regex captures (complete)

- [x] `regex-captures` returns the full match plus capture groups
- [x] unmatched groups are `nil`; no match returns `nil`
- [x] permanent tests in `tests/regex_test.rs`

## R7.21 — named blocks (complete)

- [x] `untazido` named block / early return
- [x] returns through `untamovo` with the nearest matching name
- [x] permanent tests in `tests/condition_test.rs`

## R15.1 — LSP navigation (complete)

- [x] `textDocument/hover` with builtin/special-form/definition details
- [x] `textDocument/definition` and `textDocument/references`
- [x] `textDocument/rename` returning workspace edits
- [x] permanent tests in `tests/lsp_test.rs`

## R11.8 — package search and local publish (complete)

- [x] `tiga mitosi <query> [dir]` searches registry index names
- [x] `tiga valomovo [dir]` copies a project into a local registry and writes a
      checksummed release entry
- [x] publishing rejects remote registries and path dependencies
- [x] permanent tests in `tests/pkg_test.rs`

## R15.2 — LSP open-document navigation (complete)

- [x] definition/references/rename search every open document
- [x] workspace edits include all matching open documents
- [x] permanent tests in `tests/lsp_test.rs`

## R9.17 — VM FFI argument width (complete)

- [x] `mite`/`mite_str` accept 3–4 integer arguments in the VM
- [x] C test helper `mita_test_sum4`
- [x] permanent test in `tests/vm_tests.rs`

## R7.22 — Unicode normalization (complete)

- [x] `string-normalize` with NFC/NFD/NFKC/NFKD forms
- [x] permanent tests in `tests/string_normalize_test.rs`

## R15.3 — LSP workspace indexing (complete)

- [x] index `.mita` files under `rootUri` at initialize
- [x] definition/references/rename include indexed files
- [x] permanent test in `tests/lsp_test.rs`

## R9.18 — ESP32-family object targets (complete)

- [x] target aliases for ESP32, S2/S3, C2/C3/C5/C6/C61, H2/H4/H21, and P4
- [x] `--emit-object` emits Xtensa/RISC-V relocatable ELF objects
- [x] target/attribute matrix documented; bootable ESP-IDF runtime remains
      separate
- [x] permanent test in `tests/native_build.rs`

## R9.19 — environment-driven ESP-IDF discovery (complete)

- [x] `MITA_IDF_PATH`/`IDF_PATH` and `MITA_IDF_TOOLS_PATH`/`IDF_TOOLS_PATH`
- [x] `MITA_IDF_PY`/`<IDF_PATH>/tools/idf.py` and `MITA_IDF_PYTHON`
- [x] `IdfConfig` exports resolved paths to `idf.py`
- [x] no hard-coded installation path; tests in `src/backend/idf.rs`

## R9.20 — automatic ESP-IDF builds (complete)

- [x] ESP targets auto-discover ESP-IDF and generate a project
- [x] `idf.py set-target <chip> build` runs with the resolved environment
- [x] `MITA_ESP_IDF=1` runtime excludes POSIX-only system features
- [x] object-only mode remains available with `--emit-object`
- [x] fake-IDF integration test and runtime host-compile test
