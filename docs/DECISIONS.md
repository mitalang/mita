# Autonomous Decisions

Default choices for the implementation loop. If a decision is not listed here,
choose the smallest change consistent with the existing VM/compiler architecture
and the roadmap, write it down here, and continue.

## Process

- Every slice: failing test first → minimal implementation → `cargo test` →
  commit → update `docs/ROADMAP.md` and `docs/NEXT.md`.
- Do not ask questions; record choices in this file.
- Keep research notes under `~/mita-research/`, outside this repository.
- Never commit `CONTRIBUTING.md` unless the user explicitly says it is part of
  the work.
- Keep the working tree focused; stage only files for the current slice.

## R3 modules

- Module syntax: `(module name form...)`, top-level only.
- Definitions are stored as `name/binding` globals.
- Module-local unqualified resolution wins over globals/builtins.
- `movoin` path is a string; relative paths resolve from the importing file's
  directory first, then the process CWD, then `MITA_PATH`. Circular imports are
  rejected with the full import chain.
- Import cache key is the canonical path.
- CLI directory loading parses every immediate `*.mita` file, builds the
  `movoin` graph, topologically sorts dependencies, and rejects cycles before
  executing any file. Files without import edges stay lexicographic.
- `valomovo` is currently an accepted declaration; visibility enforcement is
  deferred to R3.2.
- Nested modules are rejected.
- Macros are still global; module-scoped macros are deferred.

## R4 numbers

- Add f64 as `Value::Float`; keep integers exact.
- Mixed arithmetic promotes to float when either operand is a float.
- Numeric equality/comparison across int/float compares numerically; equality
  stays `da`/`nye`, unlike `shato`'s structural list equality. R4.2 covers the
  core arithmetic and comparison builtins; auxiliary numeric builtins follow
  in R4.3.
- Float printing uses Rust's shortest round-trip `Debug` form (`3.0`, not `3`).
- Division by zero is a runtime error in both integer and float paths.
- `max`/`min` return the winning operand unchanged (no forced promotion).
- Rounding builtins preserve the input type; float input returns float.
- `mod` on floats uses truncated `%` remainder, matching Rust semantics.
- Bitwise builtins are integer-only. `logand`/`logior`/`logxor` fold with
  identities `-1`/`0`/`0`; `ash` uses low-64-bit wrapping and sign fill.
- Integer arithmetic overflow is a clean `overflow` runtime error, not silent
  wrapping. `ash` is the explicit exception (low-64-bit wrapping).
- Character literals use `#\a`, named `#\space` etc., and `#\xNN` hex.
  `Value::Char(char)` is distinct from strings.
- High-level string builtins index by Unicode scalar values; `sys_string_*`
  stays byte-oriented for protocol parsing.
- String conversions are strict: `string->symbol` accepts strings only and
  `symbol->string` accepts symbols only.
- Output has two modes: `display` (human-readable, raw strings/chars) and
  `write` (machine-readable). `beru` remains the line-oriented debug printer.
- `format` supports `~a`, `~s`, `~d`, `~x`, `~o`, `~b`, `~c`, `~~`, `~%`;
  no width/precision yet.
- Vectors are mutable `Rc<RefCell<Vec<Value>>>` with structural equality and
  `#(...)` printing. No vector literal syntax yet.
- `mitotiga` (hash tables) are mutable and keyed by atoms only; float keys use bit-pattern
  equality. Hash-table equality is identity.
- Bytevectors are mutable `Rc<RefCell<Vec<u8>>>` with `#u8(...)` printing and
  structural equality. Byte values are validated to 0..255.
- Structs are mutable named records with positional fields, identity equality,
  and `#<name ...>` printing. No inheritance or named field access yet.
- `zidokuzi` follows Scheme semantics: all cells allocated before inits run.
  Named `zido` desugars to `zidokuzi` plus an immediate call.
- Variadic formals support fixed params plus a dotted rest (`(a b . rest)`).
  `num_params` is the minimum arity; `num_fixed` is the number of fixed slots.
- `domusi` is a special form, returns `nil`, and uses the standard truthiness
  rule (only `da`/`Bool(true)`). Native `domusi` is deferred.
- Cons pairs are immutable. Mutable state uses vectors, structs, or hash tables;
  no `set-car!`/`set-cdr!` will be added to the core.
- Regex uses the system POSIX ERE engine. `regex-captures` returns the full
  match plus capture groups; replacement strings remain literal (no capture
  expansion).
- JSON objects are hash tables with string keys; arrays are vectors; `null`
  maps to nil. Stringify accepts proper lists, vectors, and string-keyed hash
  tables; object key order is unspecified.
- Native `domusi` compiles to loop blocks; native `dalasi` uses `mita_eq`
  against literal datums. Both share VM semantics for the supported subset.
- GC phases: (1) non-moving cycle collector over `Rc`; (2) strong arena +
  non-moving mark-sweep; (3) incremental tri-color marking with write barriers.
  `pupukuzi` uses a stop-the-world snapshot and worker threads for parallel
  marking. `pupudomu` marks a shared graph on a background thread while the
  mutator continues; write barriers shade new values into that graph, and
  `pupusada` joins and sweeps without a final remark. JVM
  G1/ZGC/Shenandoah are rejected because they require moving or colored-pointer
  heaps that conflict with `Rc`/FFI.
- `--profile` is a call-count profiler, not a sampling/time profiler; output
  goes to stderr and does not change execution.
- Benchmark thresholds are intentionally generous (30s) smoke limits, not
  performance targets; they guard against pathological regressions only.
- Date/time uses UTC only: `sys_utc_time` returns six numbers and
  `sys_sleep_ms` accepts non-negative integers.
- Multiple values use `Value::Values`; a single value is returned directly and
  zero/multiple values are wrapped. `zidotiga` (parallel), `zidotigakucha`
  (sequential), and `sadatiga` (top-level) are Hilichurlian binding forms;
  `values`, `call-with-values`, `values->list`, and `list->values` remain
  low-level primitive names.
- Optional parameters use `&kucha`; `&tiga` is the explicit rest marker;
  `&sama` starts keyword parameters. Keyword calls use `&name value` pairs,
  missing keys bind nil, unknown keys are ignored, and keyword formals must be
  last. Missing optionals bind to nil, and non-variadic arity is a closed
  range.
- `string-normalize` uses `unicode-normalization` for NFC/NFD/NFKC/NFKD.
- `mite`/`mite_str` accept 0–2 int/string arguments or 3–4 integer arguments in
  the VM; native FFI remains 0–2.
- `apply`/`eval` are builtins; `eval` compiles with a fresh macro environment
  and shares the current VM's globals. `VM::call_value` isolates caller frames,
  registers, and the explicit stack while the callee runs.
- `zidodomu` uses its test as a termination condition, evaluates all step
  expressions before storing any step, and returns the last result form (or
  nil). `tigadomu` is a library macro over proper lists.
- `dalasi` evaluates its key once, compares datums with `shato` semantics, and
  returns `nil` when nothing matches and there is no `else`. Native `dalasi` is
  deferred.
- Register allocation stays linear and 6-bit. Calls spill evaluated arguments
  to frame cells once `next_reg` reaches 56; spilled values are materialized
  directly into `X10+` for the call and released afterwards. When any argument
  is spilled, all remaining register arguments are spilled too, so loading
  cells cannot clobber a later argument. `ka`, `dala`, `dalasi`, and
  `tigadala` compile branch bodies into a reserved result register, and list
  patterns reuse the source register for the cdr. Pathological car-position
  pattern nesting can still exhaust the 64-register file and fails cleanly.
- Non-blocking HTTP is single-threaded and poll-based: `sys_wait_readable`
  polls a listener/stream, `sys_read_http_timeout` reads one bounded request,
  and the server closes idle or slow clients instead of blocking. There is no
  cooperative task scheduler or thread runtime yet; requests are still handled
  one at a time.
- Packages use a line-oriented manifest and a generated `mita.lock`. Version
  requirements support exact versions, `=`, `^`, `~`, and comparison operators;
  install selects the highest satisfying version. Registries are directories,
  or `http(s)://`/`file://` tarballs with `<name>/<version>/...` entries at the
  top level; downloaded tarballs are cached under `~/.mita/cache` by URL hash.
  Installs live under `.mita/packages/<name>/<version>`, and `tiga domu` adds
  locked package directories to `MITA_PATH`. There is no signature,
  checksum, or transitive dependency resolution yet.
- The debugger is bytecode-oriented and source-line based. `FuncObject.files`
  parallels `FuncObject.spans`, so debug pauses and debugger backtraces show
  `file:line:col` even across `movoin` imports. Breakpoint arguments remain
  line-only; the file is shown for each hit, not used to filter breakpoints.
 Breakpoints match
  `FuncObject.spans` line numbers, not file identities, so multi-file programs
  share line breakpoints. Stepping pauses before each instruction; there is no
  step-over/step-out or named-local view yet, but registers and cells are
  printed. Commands use stdin and diagnostics use stderr to keep stdout clean.
- The LSP server is dependency-free: JSON-RPC over stdio with full-document
  sync, structural/parser diagnostics, static keyword/builtin completion, and
  hover, definition, references, and rename across open documents and `.mita`
  files indexed from `rootUri`. It does not yet implement incremental sync or
  UTF-16 position mapping beyond ASCII code units.
- Cross-platform support is compile-first: Unix-only facilities (`syscall`,
  uid/gid, signals, fork/waitpid, poll-based socket waits, POSIX regex) are
  `#[cfg(unix)]`; non-Unix builds register stubs that raise a clean
  `(error "platform" ...)`. Core VM, compiler, files, strings, JSON, `std::net`
  sockets, HTTP helpers, packages, tooling, and GC use std and compile on
  Windows/macOS. CI runs `cargo check --all-targets` on macOS and Windows.
- Concurrency is process-based rather than shared-memory threads: `sys_spawn`
  forks the VM and runs a zero-argument closure in the child, and
  `sys_waitpid` collects its exit code. This preserves `Rc`-based VM safety and
  gives real parallelism without `Send` requirements. Non-blocking HTTP covers
  async I/O. There is no cooperative scheduler or shared-state thread API.
- Big integers use a minimal base-1e9 magnitude representation with schoolbook
  arithmetic and long division. `Value::BigInt(Rc<BigInt>)` is exact with
  integers and other bignums; mixing with rationals or floats promotes to
  float (lossy), and mixing with complex promotes to complex. Literals are
  constructed with `(bigint "...")` rather than reader syntax.
- Complex numbers are a first-class `Value::Complex(f64, f64)`. Any operand
  pair containing a complex promotes to complex (`(real, 0)` for real
  operands); division uses the standard conjugate formula. Complex values are
  unordered, so `aba`/`unta` comparisons return false. `abs` returns the real
  magnitude; `sqrt`/`expt`/`mod`/rounding reject complex operands.
- HTTPS support uses OpenSSL directly (`libssl`/`libcrypto`) on Linux. The TLS
  listener stores an `SSL_CTX`; accepted connections become `TlsStream`s and
  reuse the normal accept/read/write/HTTP paths. Certificates are PEM file
  paths supplied to `sys_tls_listen`. TLS is blocking and Unix-only in this
  build; non-Linux platforms return a clear platform error. The native runtime
  implements the same surface with `dlopen`/`dlsym` on `libssl`/`libcrypto`, so
  native builds need no extra link flags and TLS can be absent at runtime.
  Failed handshakes return -1 so plain probes cannot terminate the accept loop.
- CLI subcommands are Hilichurlian: `domu` (run), `sada` (native build),
  `dada` (formatter), `tiga` (package manager) with `zido`/`tomo`/`domu`
  for init/install/run. `lsp` remains the protocol name. English subcommand
  aliases are removed.
- R12 standard-library helpers use Hilichurlian names when they are written
  in `odomu` (for example `sitomo`, `mosiunta`, `tigadu`, `manitiga`,
  `sadaberusi`). Low-level primitives that mirror established string/char/
  vector APIs stay English (`string-upcase`, `char->integer`, `vector-map`) to
  match the existing builtin layer. The list-library `si` remains single-list;
  `sitomo` is the multi-list map.
- Rational numbers are a first-class `Value::Rational(i64, i64)` normalized
  by gcd with a positive denominator. Arithmetic uses checked `i128`
  intermediates and reports overflow rather than silently wrapping. Mixing
  rationals with integers promotes to rationals; mixing with floats promotes to
  floats. `gusha` on two integers keeps its historical truncating integer
  semantics; rationals only appear through `ratio` or rational operands.
- Native memory uses a conservative, non-moving mark-sweep collector. Tracked
  heap objects are strings/symbols, conses, closures, cells, and environment
  arrays. Roots come from the C stack, `setjmp`-saved registers, and the active
  handler value; false positives keep objects alive. Collection is explicit via
  `(pupu)` (returns reclaimed objects) and `(pupumani)` (returns live objects).
  There is no automatic allocation-triggered collection, compaction, or finalizer.
- Native conditions use a fixed handler stack of `jmp_buf`s. `mita_throw`
  longjmps to the innermost guard; `mita_panic` converts runtime failures to
  `(error "runtime" "message")` when a guard is active and aborts otherwise.
  `mita_guard` invokes the handler outside its guard, and
  `mita_unwind_protect` keeps its handler active while the body runs, then
  runs cleanup before rethrowing. Native error kinds are coarse (`runtime`)
  compared with the VM's specific kinds.
- Native HTTP helpers mirror the VM's list shape
  `(method path query version headers body)` and include URL decoding, body
  length, CLF timestamps/access logs, and response formatting. `sys_read_http`
  is blocking; the non-blocking timeout variant remains VM-only. `odomu/http.mita`
  still relies on a few VM-only helpers (`sys_args`, file access) for complete
  examples.
- Native macro support runs the same `MacroEnv`/tree evaluator expansion as the
  VM before native codegen. `samasada` forms are consumed during expansion;
  quote forms are left untouched. Nested `samasada`, module-scoped macros, and
  native conditions remain unsupported.
- Native sockets are thin POSIX wrappers over `getaddrinfo`/`socket`/`bind`/
  `listen`/`accept`/`connect`/`read`/`write`/`close`. Descriptors are integers
  and `sys_peer_addr` returns a numeric IP string. `odomu/net.mita` can run on the
  native backend; `odomu/http.mita` still needs the HTTP-specific helpers.
- Native string support mirrors the VM for `string_length`, `substring`,
  `string=?`, `string->symbol`, `symbol->string`, `number->string`, `display`,
  and `write`. Indices are Unicode scalar values; native still lacks chars,
  `string_ref`, `format`, and the port/string-buffer APIs.
- Native FFI mirrors the VM's `mite`/`mite_str` surface: `dlopen`/`dlsym`
  with 0-2 int or string arguments and an int/string result. Library handles
  are cached by path for the process lifetime. There is no type signature
  metadata; the runtime dispatches on the MITA argument tags. Native linking
  adds `-ldl`.
- Native closures use boxed locals: every parameter, rest binding, and `zido`
  binding is allocated as a runtime cell, and closure environments are heap
  arrays of cell pointers. `movo` updates the cell, so sibling and nested
  closures observe the same mutation as the defining frame. `sada` functions
  and non-capturing lambdas pass a null environment; the generated function ABI
  is `(env, args, argc)`.
- `mita dada` is a conservative token-level formatter rather than an AST
  pretty-printer: it preserves comments and literal spellings, normalizes
  indentation/spacing, separates top-level forms, and keeps original line
  breaks (collapsing runs to one blank line). It does not wrap or reflow long
  forms.
- `tigadala` is the pattern-matching form: `(tigadala key (pattern body ...)
  ...)`. Patterns are `_`, literal atoms, unquoted binding symbols, `(plata
  datum)` quoted literals, `(? name [subpattern])`, and recursive list/dotted
  structures. `(else body ...)`, bare expressions, and top-level `(plata ...)`
  clauses are defaults; a quoted literal is matched with a nested pattern such
  as `((plata foo) body)`. Keys evaluate once, pattern bindings are
  clause-local, and no match returns `nil`. Native `tigadala` is deferred.
- Filesystem helpers use Rust `std::fs`, return booleans for predictably
  fallible mutations, and raise clean `io` errors for inspection failures.
  `sys_list_dir` sorts entry names.
- Environment/process helpers use `std::env` and `sh -c`; `sys_system` returns
  the exit code (`-1` when killed by a signal). `sys_stdin_read_line` returns
  nil at EOF.
- `sys_connect` returns a stream fd usable with the existing socket helpers;
  failures raise `io` errors.
- Register allocation reuses temporaries once values are dead. Deeply nested
  expressions that still exceed 64 registers fail with a clean compile error;
  spilling is implemented for call arguments; see the R8.2 decision.
- CLI `-e` evaluates and prints in argument order; `--help`/`--version` exit 0.
  Script mode keeps the existing behavior.
- A directory argument parses every immediate `*.mita` file, resolves `movoin`
  edges, loads dependencies before dependents, and rejects circular imports
  before executing anything. Independent files stay lexicographically sorted.
  Subdirectories are not scanned and no new flag is added; a directory with no
  `.mita` files is an error.
- `--trace` writes call/return lines to stderr only and never changes stdout or
  program behavior. Builtins are not traced.
- `odomu.mita` is an in-tree loader for `odomu/core.mita`,
  `odomu/macros.mita`, `odomu/lib.mita`, and `odomu/seq.mita`; run it from the
  project root or expose the directory via `MITA_PATH`.
- The `mita` CLI embeds those four odomu sources with `include_str!` and loads
  them at startup before user actions. `cargo build --features nyaodumo`
  compiles the same binary without the embedded standard library; the explicit
  `odomu.mita` loader remains for source checkouts and dependency overrides.
- The tree evaluator supports top-level `movoin` with a canonical-path import
  cache; imported `sada` forms are also evaluated into the macro tree context.
- `(movoin "path")` resolves relative to the importing file first, then the
  CWD, then `MITA_PATH` directories. The cache key is the canonical path.
  Circular imports are rejected with the full chain. Packages installed by
  `mita tiga tomo` are added to `MITA_PATH` by `mita tiga domu`.
- `--sandbox` is a coarse capability switch: FFI, shell, filesystem, environment
  writes, and socket creation are blocked with a clean `sandbox` error. It is
  not a per-path or per-host policy engine.
- `mita.pkg` v2 is an S-expression manifest with package identity, paths,
  registry, dependencies, and path dependencies. The legacy line format is
  still parsed. `mita tiga tomo` resolves transitive dependencies to one
  version per package, verifies SHA-256 checksums, writes a v2 `mita.lock`, and
  installs into `.mita/packages`. `tiga tomo` keeps locked versions when they
  still satisfy the manifest; `tiga movo` re-resolves and rewrites the lock;
  `tiga tigasi` lists locked packages. `mita tiga domu` prepends manifest,
  locked registry, and locked path dependencies to `MITA_PATH`. V2 registries use
  `index/<name>` plus `packages/<name>/<version>/`; the old flat registry
  layout is intentionally unsupported.
- Deferred phases are recorded in `docs/NEXT.md`; they must not silently
  change VM semantics when they resume.
- Internal defines are `(sada ...)` blocks inside `in`; they desugar to
  `zidokuzi` over the remaining forms and never leak out of that `in` scope.
- `muhemovo` evaluates the target before arguments. `read` parses one datum
  from a string and unwraps `plata` quote sugar; ports are deferred.
- `--dump-bytecode` is a developer aid: disassembly goes to stdout and does not
  change execution.
- The REPL accumulates input until parentheses, strings, and block comments
  balance; whitespace-only lines outside a form are ignored. `!!`/`!n`
  expand from in-memory history before parsing.
- Module macros are keyed by `module/name`; unqualified resolution checks the
  current module first, then global macros.
- Output-string ports are mutable buffers with explicit `write-to`/
  `display-to`/`write-string` append operations. Input files are read into
  memory at open time; output files are written and flushed per operation.
  Closing a port only marks it closed.
- Lambda docstrings are the first body form only when it is a string and at
  least one body form follows. Multiple body forms imply `in`.
- Native variadic closures store a minimum arity plus a variadic flag; rest
  lists are packed by the C runtime, not by MLIR loops.
- Native MLIR symbols are sanitized (`-`/`?`/etc. become `_`); source names stay
  unchanged in the VM.
- `upasi` is a real cons predicate in both the tree interpreter and VM; the
  previous odomu definition incorrectly returned true for atoms.
- `muhedala` is an odomu macro over a variadic `muhe` plus `apply`; it supports
  fixed, dotted, and atom-rest clauses and is VM-only.
- `untazido` is a named block built on restarts; `untamovo` returns from the
  nearest matching block. It is VM-only.
- LSP navigation parses all open documents and matches symbols textually.
  Definition, references, and rename span open documents and workspace files
  indexed from `rootUri`.
- Structured errors are `(error kind "message")` lists; `error?`,
  `error-kind`, and `error-message` are the stable accessors. `platamuhe` is
  sugar for `platasi` with the body first. `untamovodala` establishes named
  restarts, and `untamovo` unwinds to the nearest matching restart; both are
  macros over `platasi` with a tagged raise value, so restarts are dynamic-exit
  only and VM-only.
- Canonical keywords are Hilichurlian: `platashato`/`nyeplata`/`nyeplatatomo`,
  `zidokuzi`, `domusi`, `dalasi`, `tigadala`, `platasi`, `plataunta`, `upano`, `tigasada`,
  `movoin`, `valomovo`, `samasada`, `muhemovo`. Old English spellings are not
  keywords and receive no compatibility aliasing.
- Native `muhemovo` follows VM evaluation order (target first) and uses
  `mita_call`; no native tail-call guarantee for `muhemovo`.
- Internal defines and `apply`/`eval`/`read` remain deferred.
- Bignum/rational/complex are later slices.
- Native backend parity for floats is deferred until the VM semantics are
  stable; it must return a clear error, never silently emit a symbol.

## R5 strings/chars

- Add a distinct char value before changing string indexing.
- Unicode-safe operations take precedence over byte-compatible fast paths.
- `format`/ports are later slices.

## R6 containers

- Vectors are mutable `Rc<RefCell<Vec<Value>>>`.
- `mitotiga` tables are keyed by structural equality for now.
- `apply`/`eval`/`read` come after the data types.

## R8/R9 runtime

- Prefer a cycle collector before changing VM frame layout.
- Native parity follows VM semantics; do not invent native-only behavior.
- A native feature is only “done” when the VM equivalent has a test.

## General

- No new dependencies unless the spec explicitly requires them.
- Keep public behavior documented in README/AGENTS in the same commit.
- Every new opcode gets a disasm entry and a test.
- Every new special form gets a permanent test and README coverage.
