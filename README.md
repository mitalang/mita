# The MITA Programming Language

🥩 dada!

MITA (Machine Instruction for Teyvat Automaton) is a programming language that hilichurls use for control Khaenri'ah automaton.
Ella Musk found this source code specification in a remarkable chest and transcripted into English for non-Teyvat people to study.

MITA looks like LISP programming language on Earth, here is an example.

```lisp
(upa 'olah 'odomu)
```
which returns `(olah . odomu)` meaning "hello friend"

Other dada example:
```
(lalalakukucha '((1 2) (3 4) ((5 6)) (7 8)))
```
which returns `5` (derived from [CADR function from lisp](http://clhs.lisp.se/Body/f_car_c.htm))


### Getting start

#### Binary Download
Download the latest binary from Github releases
https://github.com/mitalang/mita/releases/

#### Install from Source
```bash
git clone https://github.com/mitalang/mita.git
cd mita
cargo install --path .
mita
```

The standard library is embedded in the `mita` binary and loaded at startup,
so `mita app.mita` already has the `odomu` functions. The explicit loader is
still available when working from a source checkout:

```bash
mita odomu.mita
```

To build a minimal `mita` without the embedded standard library:

```bash
cargo build --release --features nyaodumo
cargo install --path . --features nyaodumo
```

Network primitives live in `odomu/net.mita`; the standard library is already
available:

```bash
mita odomu/net.mita app.mita
```

#### GitHub Actions

`setup-mita` downloads a release, verifies its checksum, and adds `mita` to
`PATH`:

```yaml
jobs:
  run:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: mitalang/mita@v0.1.0
      - run: mita examples/hello.mita
```

| Input | Default | Meaning |
|---|---|---|
| `version` | the action ref, else the latest release | Release to install, e.g. `v0.1.0` |
| `source` | `false` | Build from a git ref instead of downloading a release |
| `ref` | the action ref, else `main` | Ref to build when `source` is `true` |
| `native` | `false` | Install LLVM/MLIR 19 so `mita sada` works (Linux only) |

Outputs: `mita` (binary path), `bin` (directory added to `PATH`), `version`.

Branches, pull requests, and commits without a release build from source:

```yaml
      - uses: mitalang/mita@main
        with:
          source: true
```

Releases are cut by `.github/workflows/release.yml` when a `v*` tag is pushed:
linux/darwin/windows archives plus `mita_<version>_checksums.txt`.

### CLI

CLI subcommands use Hilichurlian names:

| Command | Meaning |
|---|---|
| `mita domu ...` | run files/expressions (same as the default invocation) |
| `mita sada ...` | compile to a native Linux ELF |
| `mita dada ...` | format source |
| `mita tiga zido` | create a package |
| `mita tiga tomo` | install locked package dependencies |
| `mita tiga movo` | update dependencies and rewrite the lock |
| `mita tiga tigasi` | list locked packages |
| `mita tiga mitosi <query>` | search registry packages |
| `mita tiga valomovo` | publish the project to a local registry |
| `mita tiga domu` | run a package |
| `mita lsp` | language server (protocol name) |

```bash
mita --help
mita --version
mita -e "(celi 1 2)"          # prints 3 and exits
mita program.mita              # load then enter the REPL
mita path/to/library           # load every immediate *.mita file in the dir
mita program.mita -- arg1 arg2 # script args via sys_args
mita --debug app.mita          # pause at entry; use c/s/bt/q
mita --debug --break 12 app.mita
mita lsp                       # Language Server Protocol on stdin/stdout
mita dada app.mita              # print formatted source
mita dada --check app.mita      # exit 1 if formatting differs
mita dada -w app.mita lib.mita  # rewrite files in place
mita tiga zido myproj           # create myproj/mita.pkg + main.mita
mita tiga tomo myproj           # resolve deps from the registry into .mita/packages
mita tiga movo myproj           # update deps and rewrite mita.lock
mita tiga tigasi myproj         # list locked packages
mita tiga domu myproj           # run the manifest main
```

- `-e <expr>` may be repeated and runs interleaved with file arguments in the
  order given; `-e` mode exits after the actions instead of entering the REPL.
- A directory argument reads all immediate `*.mita` files, resolves their
  `movoin` dependencies, and loads dependencies first. Independent files keep
  lexicographic order. Circular imports are rejected before any file runs.
  Subdirectories are not scanned. `mita domu <dir>` does the same.
- `--help`/`-h` and `--version`/`-V` exit 0.
- `-sexpr`, `-doprompt`, and `-prompt` keep their existing behavior.
- The REPL buffers multi-line forms until parentheses, strings, and block
  comments are balanced; continuation lines use the `... ` prompt.
- REPL history: `!!` repeats the last form and `!n` repeats entry `n`.
- REPL completion: `?prefix` prints matching keywords and builtins (for example
  `?tiga`). Unmatched `)` and unclosed `(` at EOF are reported with `line:col`.
- `sys_spawn` forks the VM and runs a zero-argument closure in a child process;
  `sys_waitpid` returns its exit code. This is process-based concurrency, not a
  shared-memory thread API.
- `mita lsp` speaks JSON-RPC over stdio: initialize/shutdown, full document
  sync, parser/paren diagnostics, completion, hover, go-to-definition,
  references, and rename. Navigation spans open documents and `.mita` files
  indexed from the server's `rootUri`.
- `--debug` starts the bytecode debugger and pauses at the first instruction.
  `--break <line>` adds a source-line breakpoint. Debug pauses and backtraces
  show `file:line:col`, including functions loaded through `movoin`. Debugger commands: `c`/`continue`,
  `s`/`step`, `b <line>`, `d <line>`, `bt`, `i`, `h`, and `q`. Debug output and
  the prompt use stderr; the program's stdout is unchanged.
- `--trace` prints closure calls and returns to stderr (stdout and results are
  unchanged). Tail calls print the new entry and reuse the frame.
- `--sandbox` blocks FFI, shell, filesystem, environment writes, and socket
  creation with a clean `sandbox` error. Pure language features keep working.
- `--dump-bytecode` prints the compiled top-level function and nested closures
  before running.
- `--profile` counts closure calls (including calls through `muhemovo`/`apply`)
  and prints a summary to stderr.
- `mita dada` re-indents and normalizes whitespace without changing tokens.
  Strings, character literals, line comments, and block comments are preserved
  verbatim. It reads stdin by default; `--check` reports files that would
  change, and `-w`/`--write` rewrites files in place.
- `mita.pkg` accepts a v2 S-expression manifest:

  ```lisp
  (mita-package
    (name "app")
    (version "0.1.0")
    (main "main.mita")
    (paths "lib")
    (registry "path-or-url")
    (dependencies
      (dep "odomu" "^0.1.0")
      (dep "local" (path "../local"))))
  ```

  The legacy line format (`path`, `main`, `registry`, `dep`) is still read.
  `tiga tomo` resolves direct and transitive dependencies to one version per
  package name, verifies SHA-256 checksums, copies registry packages under
  `.mita/packages/<name>/<version>`, and writes a v2 `mita.lock` containing
  sources, checksums, and dependency names. `tiga tomo` keeps locked versions
  when they still satisfy the manifest; `tiga movo` re-resolves them. Path
  dependencies are used in place. `tiga domu` adds manifest paths, locked registry directories, and
  locked path dependencies to `MITA_PATH`, then exits after the program.
  `tiga mitosi <query>` searches registry index names and prints available
  versions. `tiga valomovo` copies the project into
  `packages/<name>/<version>` and appends a checksummed release to `index/<name>`.
  Publishing requires a local registry path and rejects path dependencies.

  A v2 registry is a directory or `http(s)://`/`file://` tarball with:

  ```text
  index/<name>
  packages/<name>/<version>/...
  ```

  `index/<name>` contains `(release (version "...") (checksum "sha256:...")
  (dependencies ...))` forms. The old `<name>/<version>/...` registry layout is
  intentionally not supported. `MITA_REGISTRY` supplies the default registry.
  Requirements accept `*`, `1.2.3`, `=`, `^`, `~`, `<`, `<=`, `>`, and `>=`.

### Native builds

`mita sada` compiles `.mita` sources to a native Linux ELF via MLIR/LLVM, without the bytecode VM. The native subset includes closures, FFI (`mite`/`mite_str`), integer/float arithmetic, chars, lists, vectors, bytevectors, hash tables, structs, ports, control flow, core string operations, TCP sockets and HTTP helpers, macros, conditions, conservative GC, and the syscall helpers listed below. It generates MLIR (LLVM dialect), lowers it to LLVM IR with `mlir-translate`, emits an object with `llc`, and links it with an embedded C runtime using the target C compiler.

```bash
mita sada --target x86_64-unknown-linux-gnu app.mita -o app
mita sada --target aarch64-unknown-linux-gnu app.mita -o app-arm64
mita sada --target riscv64-unknown-linux-gnu app.mita -o app-riscv64
mita sada --target esp32c3 app.mita -o build     # ESP-IDF project + build
mita sada --target esp32c3 --emit-object app.mita -o app.o  # object only
```

The VM, compiler, standard library, formatter, LSP, debugger, package tools,
and GC are portable Rust and compile on Linux, macOS, and Windows. Unix-only
facilities (`syscall`, uid/gid, signals, `sys_spawn`/`sys_waitpid`, poll-based
socket waits, POSIX regex) are disabled on Windows with clean `platform`
errors. Native `mita sada` targets Linux ELF and requires the LLVM toolchain
below.

Requirements:

- `libssl-dev` for the Linux TLS/HTTPS server.
- `mlir-translate`, `llc`, `clang`, and `ld.lld` from LLVM/MLIR 19 (`apt install llvm-19 mlir-19-tools clang-19 lld-19`), on PATH or in `/usr/lib/llvm-19/bin`.
- For cross targets, the target libc and GCC runtime libraries: `libc6-dev-arm64-cross`, `libc6-dev-riscv64-cross`, and `libgcc-*-dev-{arm64,riscv64}-cross`. `clang` drives `ld.lld`; no `gcc`/`cc` executable is invoked.
- To *run* cross binaries on the host, use `qemu-aarch64 -L /usr/aarch64-linux-gnu <exe>` or `qemu-riscv64 -L /usr/riscv64-linux-gnu <exe>`.

### ESP32-family object targets

`--target` also accepts the ESP32 family. Without `--emit-object`, MITA
auto-discovers ESP-IDF (`MITA_IDF_PATH` then `IDF_PATH`), generates an IDF
project, and runs `idf.py set-target <chip> build`. With `--emit-object`, it
emits only a relocatable LLVM object and does not need ESP-IDF.

| target | core | LLVM triple | attributes |
|---|---|---|---|
| `esp32` | Xtensa LX6 | `xtensa-esp32-elf` | generic |
| `esp32s2` / `esp32s3` | Xtensa LX7 | `xtensa-esp32s2-elf` / `xtensa-esp32s3-elf` | generic |
| `esp32c2` / `esp32c3` | RISC-V | `riscv32-esp-elf` | `+m,+c` |
| `esp32c5` / `esp32c6` / `esp32c61` | RISC-V | `riscv32-esp-elf` | `+m,+a,+c` (C61 conservative) |
| `esp32h2` / `esp32h4` / `esp32h21` | RISC-V | `riscv32-esp-elf` | `+m,+a,+c` |
| `esp32p4` | RISC-V | `riscv32-esp-elf` | `+m,+a,+f,+c` |

The same targets are available for MLIR inspection with `--emit-mlir`. The
POSIX system runtime (sockets, TLS, FFI, `dlopen`, syscalls) is excluded from
the ESP-IDF runtime; core language features, lists, closures, GC, strings,
vectors, hash tables, structs, ports backed by ESP-IDF VFS, and printing are
available. Unsupported system builtins fail at link time or panic at runtime.

ESP-IDF paths are never hard-coded. Firmware builds resolve `MITA_IDF_PATH`
then `IDF_PATH`, `MITA_IDF_TOOLS_PATH` then `IDF_TOOLS_PATH`, and
`MITA_IDF_PY` then `<IDF_PATH>/tools/idf.py`. See
[`docs/esp-idf.md`](docs/esp-idf.md).

Use `--emit-mlir <path>` to inspect the generated MLIR, and `--keep-temps` to keep the intermediate object files.

### Specification
In the MITA language, all data are in the form of symbolic expressions usually referred to as S-expressions. S-expressions are of indefinite length and have a branching tree type of structure, so that significant subexpressions can be readily isolated. [1](#1)

A formal, implementation-derived specification — reader grammar, values, evaluation rules, every special form, conditions, numeric/string semantics, the native subset, and the CLI — is in [docs/language-spec.md](docs/language-spec.md).

The most elementary type of S-expression is the `unusi` (one-thing) atom/symbol. An `unusi` symbol may contain letters, digits, `_`, and the Lisp punctuation characters `- ? ! * / < > =`. It may not start with a digit.

```lisp
unusi
(unusi . dada)
foo-bar
string?
```

### Reader

- `'x` is `(plata x)`; `` `x `` is `(platashato x)`; `,x` is
  `(nyeplata x)`; `,@x` is `(nyeplatatomo x)`.
- String escapes: `\n`, `\t`, `\r`, `\0`, `\\`, and `\"`.
- `#| ... |#` block comments, nested.
- `;` starts a line comment.

### Keywords (Hilichurlian)

| Keyword | Meaning |
|---|---|
| `plata` | quote |
| `platashato` | quasi-quote |
| `nyeplata` | unquote |
| `nyeplatatomo` | unquote-splicing |
| `ka` | if |
| `dala` | cond |
| `in` | progn |
| `zido` | let / named let |
| `zidokuzi` | recursive let |
| `domusi` | while loop |
| `zidodomu` | C-style `do` loop |
| `dalasi` | case dispatch |
| `tigadala` | pattern match |
| `movo` | setq |
| `muhe` | lambda |
| `muhemovo` | call a function value |
| `sada` | defun / internal definition block |
| `sama` | type hint / declaration |
| `samasada` | macro definition |
| `platasi` | guard |
| `plataunta` | cleanup protection |
| `upano` | raise a value |
| `tigasada` | module namespace |
| `movoin` | import a file |
| `valomovo` | export declaration |

These are the only accepted spellings; the old English names are not keywords.

### Numbers, floats, and rationals (VM)

Exact rationals are constructed at runtime:

```lisp
(ratio 2 4)                 ; => 1/2
(celi (ratio 1 2) (ratio 1 3)) ; => 5/6
(celi 1 (ratio 1 2))        ; => 3/2
(celi 1.5 (ratio 1 2))      ; => 2.0
(number->string (ratio 3 4)); => "3/4"
```

- `ratio` reduces by gcd and keeps the denominator positive.
- `rational?`, `numerator`, and `denominator` inspect rationals.
- Rationals mix with integers exactly; floats promote the result to float.
- `mod` is integer/float only and rejects rationals.
- Rationals are VM-only; the native backend does not construct them.

Complex values are constructed from real and imaginary parts:

```lisp
(complex 1 2)           ; => 1+2i
(celi (complex 1 2) (complex 3 4)) ; => 4+6i
(kuzi (complex 1 2) (complex 3 4)) ; => -5+10i
(abs (complex 3 4))     ; => 5.0
(conjugate (complex 1 2)) ; => 1-2i
```

- `complex?`, `real-part`, `imag-part`, and `conjugate` inspect or transform
  complex values.
- Mixed int/rational/float operands promote to complex; complex ordering is
  unsupported, so `aba`/`unta` return `nye`.
- `sqrt`, `expt`, `mod`, and rounding reject complex operands.
- Complex values are VM-only.

Arbitrary-precision integers are constructed from strings or integers:

```lisp
(bigint "123456789012345678901234567890")
(celi (bigint "99999999999999999999") 1) ; => 100000000000000000000
(kuzi (bigint "12345678901234567890") (bigint "9876543210"))
; => 121932631124828532111263526900
```

- `bigint` accepts a decimal string or an integer; `bignum?` tests the type.
- Bignums are exact with integers and other bignums; mixing with floats or
  rationals promotes to float.
- `abs`, `mod`, `expt`, `number->string`, comparisons, and hash keys work.
- Bignums are VM-only and have no reader literal syntax yet.

Decimal literals such as `1.5` and `0.25` are reader-level `Float` values
(`Value::Float(f64)`); integer literals stay exact `Number` values.

```lisp
1.5        ; => 1.5
(shato 1.5 1.5)   ; => da
(shato 1.5 1)     ; => nye
```

- Printing uses Rust's shortest round-trip representation (`1.5`, `3.0`,
  `0.25`).
- Core arithmetic (`celi`/`lata`/`kuzi`/`gusha`) promotes an integer operand to
  float when the other side is a float. Integer-only arithmetic still returns
  an integer (`(gusha 4 2)` → `2`, not `2.0`).
- Comparisons (`aba`/`unta`/`abashato`/`untashato`) and equality
  (`shato`/`nyeshato`) compare integers and floats numerically. Results stay
  `da`/`nye`; `(shato 1 1.0)` is `da`.
- Division by zero is a runtime error in both the integer and float paths.
- `abs`, `max`/`min`, `floor`/`ceiling`/`truncate`/`round`, `expt`, `sqrt`,
  `mod`, and the sign predicates accept floats. Rounding preserves the input
  type: `(floor 2.7)` → `2.0`, `(floor 2)` → `2`. `max`/`min` return the
  winning operand unchanged, so `(min 1 2.5)` → `1`.
- `mod` on floats uses Rust's truncated `%` remainder:
  `(mod 5.5 2)` → `1.5`, `(mod -5.5 2)` → `-1.5`.
- `evenp`/`oddp` remain integer-only and raise a type error on floats.
- Integer `celi`/`lata`/`kuzi`/`gusha`, unary negation, `abs`, `mod`, and
  integer `expt` use checked i64 arithmetic. Overflow is a clean
  `(error "overflow" ...)` runtime error, never a silent wrap or Rust panic.
  Float arithmetic keeps IEEE behavior.
- Bitwise builtins are integer-only: `logand`, `logior`, `logxor` are variadic
  with identities `-1`, `0`, `0`; `lognot` is unary; `ash` shifts left for a
  positive count and arithmetically right for a negative count. `ash` keeps the
  low 64 bits and returns `0` (or sign fill) for counts beyond 63.
- Truthiness is unchanged: only `da` is true in `ka`/`dala`; float values are
  not booleans.
- The native backend rejects float literals with a clear error until native
  float parity lands. The tree interpreter can read floats but its arithmetic
  remains integer-only; the VM is the reference implementation.

### Characters (VM)

Character literals use `#\` syntax:

```lisp
#\a          ; => #\a
#\space      ; => #\space
#\newline    ; => #\newline
#\x41        ; => #\A
#\backslash  ; => #\\
```

- Named forms: `space`, `newline`, `tab`, `return`, `nul`, `backslash`.
- `Value::Char(char)` is distinct from strings: `(shato #\a "a")` is `nye`.
- Chars are not numbers; arithmetic raises a type error.
- Chars survive quote and list construction. String/char conversion and
  Unicode-safe indexing arrive in R5.2/R5.3.
- The native backend rejects char literals with a clear error.

### Strings (VM)

High-level string access is Unicode-scalar based; the low-level `sys_string_*`
helpers stay byte-oriented for HTTP parsing.

```lisp
(string_length "héllo")   ; => 5
(string_ref "héllo" 1)    ; => #\é
(substring "héllo" 1 3)   ; => "él"
(substring "héllo" 2)     ; => "llo"
```

Out-of-range indices and non-string arguments raise clean runtime errors.

```lisp
(string=? "a" "a" "a")                 ; => da
(symbol->string (string->symbol "foo")) ; => "foo"
(number->string 1.5)                    ; => "1.5"
```

Conversions are strict: `string->symbol` accepts only strings,
`symbol->string` accepts only symbols, and `number->string` accepts only
numbers.

```lisp
(display "hi")              ; prints: hi        (returns nil)
(write "hi")                ; prints: "hi"      (returns nil)
(format "~a / ~s" "x" "x")  ; => "x / \"x\""
(format "~a~%" 1)           ; => "1\n"
(format "~d ~x ~o ~b" 15 15 15 15) ; => "15 f 17 1111"
(format "~c" #\a)          ; => "a"
(string-normalize "é" 'nfd) ; => decomposed e + combining acute
```

`display` is human-readable (raw strings/chars); `write` and `beru` use the
machine-readable printer (quoted and escaped strings, `#\a` chars). `format`
supports `~a`, `~s`, `~~`, and `~%`; width/precision directives are not
implemented yet.

### Vectors (VM and native)

```lisp
(vector 1 2 3)                 ; => #(1 2 3)
(vector-ref (vector 1 2 3) 1)  ; => 2
(movo v (vector 1 2)) (vector-set! v 0 9) v   ; => #(9 2)
(vector->list (vector 1 2))    ; => (1 2)
(list->vector '(1 2))          ; => #(1 2)
```

- `vector`, `make-vector`, `vector?`, `vector-length`, `vector-ref`,
  `vector-set!`, `vector->list`, `list->vector`.
- Vectors are mutable and compare structurally with `shato`.
- Out-of-range indices, negative lengths, improper lists, and non-vector
  arguments raise clean runtime errors.
- Vectors are available in both the VM and native backend.

### Mitotiga (hash tables, VM and native)

```lisp
(movo t (mitotiga))
(mitotigamovo t 'answer 42)
(mitotigamito t 'answer)        ; => 42
(mitotigamito t 'missing 0)     ; => 0
(mitotigamitosi t 'answer)   ; => da
(mitotigamani t)              ; => 1
```

- `mitotiga`, `mitotigasi`, `mitotigamovo`, `mitotigamito`, `mitotigamitosi`,
  `mitotigaika`, `mitotigamani`, `mitotigalawa`, `mitotigakucha`.
- Keys are atoms: nil, bool, number, char, string, symbol, float. Float keys
  compare by bit pattern; `1` and `1.0` are different keys.
- Cons/vector/closure keys are clean type errors.
- Printing uses `#<mitotiga N>`; equality is identity only.
- Available in both the VM and native backend. Key order is not specified.

### Bytevectors (VM and native)

```lisp
(bytes 1 2 255)        ; => #u8(1 2 255)
(make-bytes 3 0)       ; => #u8(0 0 0)
(bytes-ref (bytes 1 2) 1)   ; => 2
(movo b (bytes 1 2)) (bytes-set! b 0 9) b   ; => #u8(9 2)
(bytes->list (bytes 1 2))   ; => (1 2)
(list->bytes '(1 2))        ; => #u8(1 2)
```

- `bytes`, `make-bytes`, `bytes?`, `bytes-length`, `bytes-ref`, `bytes-set!`,
  `bytes->list`, `list->bytes`.
- Byte values outside 0..255 raise clean `range` errors; bad indices raise
  `index` errors; improper lists are `type` errors.
- Bytevectors compare structurally and print as `#u8(...)`.
- Available in both the VM and native backend.

### Structs (VM and native)

```lisp
(movo p (make-struct 'point 1 2))
(struct-ref p 1)      ; => 2
(struct-set! p 1 9)   ; => 9
p                     ; => #<point 1 9>
(struct-name p)       ; => point
(struct-length p)     ; => 2
```

- `make-struct`, `struct?`, `struct-name`, `struct-length`, `struct-ref`,
  `struct-set!`.
- Records are mutable, named, and positional. Equality is identity only.
- Out-of-range fields are `index` errors; non-symbol names and non-struct
  arguments are `type` errors.
- Available in both the VM and native backend. Struct equality is identity only.

### Recursive bindings (VM)

```lisp
(zidokuzi ((fact (muhe (n)
                (ka (shato n 0) 1 (kuzi n (fact (lata n 1)))))))
  (fact 5))   ; => 120

(zido loop ((i 5) (acc 0))
  (ka (shato i 0) acc (loop (lata i 1) (celi acc i))))   ; => 15
```

- `zidokuzi` allocates all binding cells before evaluating any init, so
  functions can refer to themselves and to later bindings.
- `(zido name ((var init) ...) body)` is named let: sugar for a recursive
  local function plus an immediate call. Tail calls to `name` reuse the frame.
- Ordinary `(zido ((var init)) body)` is unchanged.
- Binding positions may be list/dotted patterns:
  `(zido (((a b) '(1 2))) ...)` binds `a=1`, `b=2`;
  `(zido (((a . rest) lst)) ...)` binds the tail. Missing elements bind `nil`.
- `(values a b ...)` returns multiple values, consumed by `call-with-values` or the `zidotiga` family; `(values)` returns zero values. Destructuring uses ordinary lists (`tiga` or quoted lists).

### Multiple values (VM)

```lisp
(call-with-values (muhe () (values 1 2))
                  (muhe (a b) (celi a b)))   ; => 3
(zidotiga (((a b) (muhe () (values 4 5))))
  (celi a b))                                ; => 9
(zidotigakucha (((a) (muhe () (values 1)))
                ((b) (muhe () (values (celi a 1)))))
  (tiga a b))                                ; => (1 2)
(sadatiga (a b) (muhe () (values 4 5)))
(celi a b)                                   ; => 9
(values->list (values 1 2))                  ; => (1 2)
```

- `(values ...)` returns zero, one, or multiple values as a distinct `values`
  object; a single value is returned directly.
- `call-with-values` invokes a zero-argument producer and applies the consumer
  to the produced values.
- `zidotiga` binds multiple values in parallel (`let-values`): every producer
  is evaluated before any bound name is visible.
- `zidotigakucha` binds multiple values sequentially (`let*-values`): later
  producers can refer to earlier bindings.
- `sadatiga` defines top-level names from one producer (`define-values`).
- Multiple values are not ordinary lists; use `values->list` or `list->values`
  when a list is required.

### Variadic parameters (VM)

```lisp
((muhe (a . rest) rest) 1 2 3)      ; => (2 3)
((muhe (a b . rest) rest) 1 2)      ; => nil
((muhe args args) 1 2)              ; => (1 2)

((muhe (a &kucha b) (vector a b)) 1) ; => #(1 nil)
((muhe (a &kucha b . rest) (vector a b rest)) 1 2 3)
; => #(1 2 (3))
((muhe (a &tiga rest) (vector a rest)) 1 2 3)
; => #(1 (2 3))

((muhe (a &sama b c) (vector a b c)) 1 &b 2 &c 3)
; => #(1 2 3)
((muhe (a &sama b c) (vector a b c)) 1 &b 2)
; => #(1 2 nil)
```

- Dotted formals bind fixed parameters from the left and collect the remaining
  arguments into a list.
- Pure-rest `(muhe args ...)` binds the entire argument list (minimum arity 0).
- Callers must supply at least the fixed parameters; there is no upper bound.
- `&kucha` marks optional parameters; missing optionals bind to `nil`.
- `&tiga name` binds the remaining arguments as a list, equivalent to dotted
  rest syntax.
- `&sama` marks keyword parameters. Callers pass `&name value` pairs; missing
  keywords bind to `nil`, and unknown keys are ignored. Keyword formals must be
  last.
- Optional parameters must precede the rest marker; too many arguments is an
  arity error.
- `rest` is a normal shared cell, so nested closures can capture it.

### Loops (VM)

```lisp
(zido ((i 0) (acc 0))
  (in (domusi (aba i 5)
        (in (movo acc (celi acc i))
            (movo i (celi i 1))))
      acc))   ; => 10
```

- `(domusi test body)` repeats while `test` is `da` (the standard truthiness
  rule) and returns `nil`.
- `body` is a single form; use `in` for sequencing.
- `movo` updates enclosing `zido`/`zidokuzi` cells and globals.
- `(zidodomu ((var init step) ...) (test result...) body...)` is a C-style
  loop. The test is a termination condition; all steps evaluate against the
  previous iteration before any variable is updated.
- `(tigadomu var list body)` is an `odomu.mita` macro that iterates over a list
  and binds `var` for each element.
- Nested loops work. Native `domusi`/`zidodomu` are deferred.

### Case dispatch (VM)

```lisp
(dalasi 2
  ((1) 'one)
  ((2 3) 'two-or-three)
  (else 'other))   ; => two-or-three
```

- `(dalasi key ((datum ...) expr) ... (else expr))`.
- The key is evaluated once; datums are literals or quoted literals.
- Comparison uses `shato` semantics.
- A bare final expression or `(else expr)` is the default; no match returns
  `nil`.
- Available in the VM and native backend.

### Pattern matching (VM)

```lisp
(tigadala '(1 (2 3))
  ((1 (? inner)) inner)     ; => (2 3)
  (else 'other))

(tigadala '(4 5)
  (((? a) (? b)) (vector a b))   ; => #(4 5)
  (else 'other))
```

- `(tigadala key (pattern body ...) ...)` evaluates `key` once and tries each
  clause in order.
- Patterns: `_` wildcard, literal atoms (`1`, `"x"`, `#\a`, `da`, `nil`),
  variable names that bind, `(plata datum)` quoted literals, `(? name
  [subpattern])` named bindings, and recursive list/dotted patterns.
- `(else body ...)` is the default; a bare final expression or a top-level
  `(plata ...)` clause also acts as a default. To match a quoted value, put the
  quoted pattern inside a clause: `((plata foo) body)`. No match returns
  `nil`.
- Pattern bindings are clause-local and do not leak into later clauses or the
  surrounding scope.
- Clause bodies are in tail position, so recursive match loops use constant
  stack space.
- VM-only; native `tigadala` is deferred.

### Non-blocking HTTP (VM)

`odomu/http_nonblock.mita` includes `run_server_nonblock`,
`serve_loop_nonblock`, and `handle_connection_timeout`. They use
`sys_set_nonblocking`,
`sys_wait_readable`, and `sys_read_http_timeout` to poll the listener and close
idle or slow clients instead of blocking the accept loop.

```lisp
(run_server_nonblock "127.0.0.1" 8080 handler 250)
```

`examples/nonblock_server.mita` is a complete example.

### HTTPS / TLS (Linux, VM and native)

Load `odomu/http_tls.mita` after `odomu/http.mita`:

```bash
openssl req -x509 -newkey rsa:2048 -nodes \
  -keyout key.pem -out cert.pem -days 365 \
  -subj "/CN=localhost" \
  -addext "subjectAltName=DNS:localhost,IP:127.0.0.1"

mita odomu/http.mita odomu/http_tls.mita examples/https_server.mita -- \
  8443 cert.pem key.pem
```

- `sys_tls_listen` takes `(port host cert.pem key.pem)` and loads PEM files via
  OpenSSL.
- TLS listeners reuse `sys_accept`, `sys_read_http`, `sys_write`,
  `sys_close`, and `sys_peer_addr` through the normal HTTP server loop.
- `run_server_tls` is in `odomu/http_tls.mita`; `examples/https_server.mita` is a
  complete example.
- The VM link requires OpenSSL development libraries (`libssl-dev`) on Linux;
  other platforms return a clean platform error for TLS.
- Native builds use the same API: `mita sada odomu/http.mita odomu/http_tls.mita
  examples/https_server.mita -o https_server`, then run it with a port and PEM
  files. The native runtime loads OpenSSL with `dlopen`, so no extra link flags
  are needed.
- Plain TCP probes do not kill the server: failed TLS handshakes return -1 and
  the accept loop continues.

### OS helpers (VM)

```lisp
(sys_write_file "out.txt" "hello")   ; => 5
(sys_append_file "out.txt" " world")
(sys_file_size "out.txt")            ; => 11
(sys_mkdir "tmp/dir")
(sys_list_dir ".")                   ; sorted entry names
(sys_getenv "HOME")
(sys_setenv "MITA_MODE" "test")
(sys_system "exit 7")                ; => 7
(sys_stdin_read_line)                ; one line or nil at EOF
(sys_unix_time)                      ; seconds since epoch
(sys_unix_time_ms)                   ; milliseconds since epoch
(sys_sleep_ms 10)                    ; sleep 10 ms
(sys_utc_time)                       ; => #(year month day hour minute second)
```

- Filesystem: `sys_write_file`, `sys_append_file`, `sys_delete_file`,
  `sys_rename_file`, `sys_mkdir`, `sys_is_dir`, `sys_file_size`,
  `sys_list_dir`.
- Environment/process: `sys_getenv`, `sys_setenv`, `sys_unsetenv`,
  `sys_stdin_read_line`, `sys_system`.
- Failures are clean `io` errors; wrong argument types are `type` errors.
- VM-only; native OS builtins are deferred.

### Internal definitions (VM)

`(sada ...)` may lead an `in` body to define local functions for the remaining
forms:

```lisp
(zido ((n 5))
  (in (sada ((fact (muhe (n)
                (ka (shato n 0) 1 (kuzi n (fact (lata n 1))))))))
      (fact n)))   ; => 120
```

- Definitions are scoped to the rest of that `in` form and do not leak.
- They may recurse, mutually recurse, and capture outer locals.
- A `sada` later in the body only affects forms after it.
- A bare `sada` directly in a lambda/branch body is still an error; use `in`.

### Calling function values (VM)

`muhemovo` is the Hilichurlian name for Common Lisp's `funcall`
(`muhe` = function/wish, `movo` = move/execute).

```lisp
(muhemovo (muhe (x) (celi x 1)) 2)   ; => 3
(muhemovo celi 1 2)                  ; => 3
(muhemovo (lawa (upa (muhe () 5) '())))   ; => 5
```

- `(muhemovo f arg ...)` evaluates `f` first, then the arguments left to right.
- `f` may be a closure, builtin value, or global function name.
- Tail-position `muhemovo` calls reuse the frame.
- Non-callable targets and arity mismatches are clean runtime errors.
- `apply`/`eval`/`read` are still deferred.

### Applying and evaluating (VM)

```lisp
(apply celi '(1 2))                       ; => 3
(apply celi 1 '(2 3))                     ; => 6
(apply (muhe (a . rest) rest) '(1 2 3))   ; => (2 3)
(eval (read "(celi 1 2)"))                ; => 3
(eval (read "(movo x 5)"))                ; defines x
```

- `apply` takes a function, optional leading arguments, and a final proper list
  of arguments.
- `eval` compiles a datum as MITA code; globals are shared with the current VM.
- Errors in applied/evaluated code propagate normally through `platasi`.
- `eval` uses a fresh macro environment; CLI-loaded macros are not visible.

### Reading data (VM)

```lisp
(read "42")          ; => 42
(read "(1 2 3)")     ; => (1 2 3)
(read "(1 . 2)")     ; => (1 . 2)
(read "'foo")        ; => foo
(read "\"hi\"")      ; => "hi"
(read "#\\a")        ; => #\a
(read "")            ; => nil
```

- `read` parses the first datum from a string; trailing data is ignored.
- Quote sugar (`'x`) returns the quoted datum.
- Malformed input and non-string arguments raise clean errors.
- No ports or repeated-read cursor yet.

### String ports (VM and native)

```lisp
(movo p (open-output-string))
(write-to p 1 "x")          ; machine-readable: 1 "x"
(display-to p "y")          ; human-readable: y
(write-string p "!")
(get-output-string p)       ; => "1 \"x\"y!"
(close-port p)
```

- `open-output-string`, `port?`, `write-to`, `display-to`, `write-string`,
  `get-output-string`, `close-port`.
- Input ports: `(open-input-string s)`, `(open-input-file path)`,
  `(read-line port)`, `(read-char port)`.
- File output: `(open-output-file path)`; the same `write-to`/`display-to`/
  `write-string` operations write and flush to the file.
- Ports print as `#<output-string>`, `#<input-string>`,
  `#<input-file "...">`, or `#<output-file "...">`, and compare by identity.
- Writes/reads on closed ports raise clean `port` errors; string-output buffers
  remain readable.
- `read-line` strips the trailing newline; `read-char` is Unicode-aware.
- String and file ports are available in the VM and native backend.

### Docstrings and multi-form bodies (VM)

```lisp
(sada ((add1 (muhe (x) "add one to x" (celi x 1)))))
(function-doc add1)   ; => "add one to x"
(add1 2)              ; => 3
```

- A leading string followed by at least one more body form is a docstring.
- Multiple body forms evaluate in order and return the last value.
- `(function-doc f)` returns a closure's docstring or `nil`.
- `(function? x)`, `(function-name f)`, and `(function-arity f)` inspect
  function values; builtins report `nil` for name/arity.
- A lone string body is a normal result, not a docstring.
- Native multi-form bodies/docstrings are deferred.

### Sequence and hash libraries (odomu.mita)

```lisp
(tigadada '(3 1 2))                         ; => (1 2 3)
(tigadada '(3 1 2) (muhe (a b) (unta a b))) ; => (3 2 1)
(tigadomu x '(1 2 3) (beru x))              ; iterate a list
(mitotigatiga h)                            ; mitotiga -> ((key . value) ...)
(tigamito '((a . 1) (b . 2)))               ; alist -> hash
```

- `tigadada` is merge sort; the optional comparator returns truthy when its
  first argument should come first.
- `tigadomu` iterates a proper list.
- `mitotigatiga` / `tigamito` convert between hash tables and association lists.

### Pairs are immutable

`upa` creates immutable cons pairs. There are no `set-car!`/`set-cdr!`
mutators. Use vectors (`vector-set!`), structs (`struct-set!`), or hash tables
(`mitotigamovo`) when mutable state is needed. Pairs still compare structurally
with `shato`.

### In-language tests (`odomu/test.mita`)

Load `odomu/test.mita` (the base library is embedded), then use:

```lisp
(mitodada expected actual)   ; returns da or raises (assertion-failed ...)
(dadasada (tiga
  (muhe () (mitodada 1 1))
  (muhe () (mitodada 1 2))))
; prints: 1 1
; => (1 . 1)
```

- `mitodada` compares with `shato` and raises `(assertion-failed expected actual)`.
- `dadasada` runs a list of zero-argument thunks, catches failures, prints
  `passed failed`, and returns `(passed . failed)`.
- Runtime errors in a test count as failures.

### JSON (VM)

```lisp
(json-parse "{\"a\":[1,2],\"b\":true}")
; => #<mitotiga 2>

(json-stringify (vector 1 "x" da))
; => "[1,\"x\",true]"
```

- Objects become hash tables with string keys; arrays become vectors.
- `null` → `nil`, `true`/`false` → `da`/`nye`.
- Numbers without `.`/`e` stay integers; otherwise floats.
- String escapes and UTF-16 surrogate pairs are decoded.
- `json-stringify` accepts nil/bools/numbers/strings/chars, proper lists,
  vectors, and hash tables with string/symbol keys.
- Malformed JSON and unsupported stringify values raise clean `json` errors.

### Regex (VM, POSIX ERE)

```lisp
(regex-match? "^a.*z$" "abcz")       ; => da
(regex-find "[0-9]+" "abc123def")    ; => "123"
(regex-captures "([0-9]+)-([a-z]+)" "x 123-abc y")
                                     ; => #("123-abc" "123" "abc")
(regex-replace "[0-9]+" "a1b22c" "#") ; => "a#b#c"
(regex-split "[,;]" "a,b;c")         ; => #("a" "b" "c")
```

- Uses the system POSIX extended regular expression engine.
- `regex-captures` returns a vector containing the full match followed by
  capture groups; unmatched groups are `nil`, and no match returns `nil`.
- `regex-replace` replaces every non-overlapping match with a literal string.
- Invalid patterns and NUL-containing inputs raise clean `regex` errors.
- Whole-match APIs only; capture groups are not exposed yet.

### Benchmarks

`tests/benchmark_test.rs` includes regression smoke benchmarks:

- 100,000-iteration `domusi` loop.
- Recursive `fib 20`.

Each must finish under a deliberately generous 30-second threshold so CI
catches pathological slowdowns without being timing-flaky.

### Garbage collection (VM)

Phase 1 is a non-moving cycle collector:

```lisp
(pupu)        ; clear unreachable cycles, returns the number of cleared nodes
(pupumani)  ; number of live tracked nodes
```

- Phase 1: cycle collection.
- Phase 2: the registry is a strong arena; `(pupu)` marks from VM roots and
  sweeps every unmarked tracked node, not only cycles.
- Phase 3: incremental tri-color marking with write barriers:
  `(pupumovo)`, `(pupueleka n)`, `(pupusada)`.
- `(pupukuzi [threads])` builds a graph snapshot, marks it with multiple
  worker threads, then sweeps. The mutator is stopped during the snapshot and
  marking phases.
- `(pupudomu)` starts a barrier-driven background marker while the mutator
  continues; `(pupusada)` joins it and sweeps. Mutator allocations and stores
  shade new values directly into the shared mark graph, so there is no final
  remark.
- Tracks vectors, hash tables, structs, and closure/local cells.
- Does not move objects, so FFI pointers and sockets are unaffected.
- Top-level forms clear discarded temporaries, and `zido`/`letrec`/`zidodomu`
  drop out-of-scope cells so they cannot pin garbage.
- Marking is cooperative/incremental (mutator steps); parallel marker threads
  are still future work.

### Built in function

* `muhe` anonymous function, same as `lambda` in lisp
* `upa` concat two values, same as `cons` in lisp
* `sada` function define, same as `defn` in lisp
* `lawa` get first element from list, same as `car` in lisp
* `kucha` the rest of list, `cdr`
* `celi` addition (`+`)
* `lata` subtraction (`-`)
* `kuzi` multiplication (`*`)
* `gusha` division (`/`)
* `shato` equal (`==`)
* `nyeshato` not equal (`!=`)
* `aba` less than (`<`)
* `unta` greater than (`>`)
* `abashato` less than and equal (`<=`)
* `untashato` greater than and equal (`>=`)
* `plata` quote
* `zido` let (local binding)
* `ka` if (conditional)
* `in` progn (sequential evaluation)
* `movo` setq (variable assignment); top-level `movo` defines a global, while a function-level `movo` updates an existing global
* `sama` type hint / declaration — carries a type tag that is erased at runtime
* `beru` print

Additional string/char/vector builtins:

* `string-upcase`, `string-downcase`, `string->list`, `list->string`,
  `string-append`
* `char?`, `char->integer`, `integer->char`, `char-alphabetic?`,
  `char-numeric?`, `char-whitespace?`, `char-upper-case?`,
  `char-lower-case?`, `char-upcase`, `char-downcase`
* `vector-map`, `vector-for-each`, `vector-copy`, `vector-fill!`,
  `vector-append`

### Type hints (erased)

MITA is dynamically typed. `sama` (shaman / classification) is a compiler
directive: it carries a Hilichurlian type tag for compilers and is erased from
runtime behavior.

```lisp
(sama mani (celi 1 2))                   ; => 3
(sama ((mani n) (sadaberu s)))           ; declaration; => nya
(zido ((n 0)) (sama mani (celi n du)))   ; => 2
```

Type tags:

| tag | type |
|-----|------|
| `mani` | number (hand / count / five) |
| `sadaberu` | string (`sada` solidify + `beru` speech) |
| `da` | bool |
| `unusi` | symbol / atom |
| `upa` | cons |
| `nya` | nil |
| `muhe` | closure |
| `beru` | builtin |
| `todo` | any |

* `(sama <tag> <expr>)` evaluates `<expr>`; the tag is erased at runtime.
* `(sama ((<tag> <var> ...) ...))` is a declaration; it returns `nya`.
* Type tags are matched as symbols, not evaluated; declarations do not bind
  variables (use `zido` or `muhe` for bindings).
* Type tags are validated at compile time; values are **not** checked.
* The tree interpreter, VM, and native backend all accept `sama`; the native
  backend erases hints today and reserves them for future optimization.
* `mani` is also the pre-defined value five; as a tag it is matched as a symbol
  and never evaluated.
* `sama` (shaman / classification) and `sadaberu` (solid speech) are MITA
  machine-dialect words documented in `docs/hilichurlian-naming.md`.

### Closures (VM and native)

`muhe` captures the local bindings visible where it is created. Named locals
are stored in shared cells, so closures, the defining frame, and sibling
closures all observe `movo` updates to the same binding. Free globals are not
captured; they remain live and see later `movo` changes. The VM and the native
backend support capturing closures and shared mutable cells; the legacy tree
interpreter does not.

```lisp
(sada ((make_adder (muhe (n) (muhe (x) (celi x n))))))
((make_adder 2) 3)   ; => 5
```

```lisp
(sada ((make_counter
         (muhe () (zido ((n 0))
           (muhe () (in (movo n (celi n unu)) n)))))))
(zido ((c (make_counter))) (celi (c) (c)))   ; => 3
```

Sibling closures share the same captured cell, so counters and shared state
work across the closure chain.

### Modules (VM)

```lisp
(tigasada math
  (sada ((add (muhe (a b) (celi a b)))))
  (movo pi 3))

(math/add 2 3)   ; => 5
math/pi          ; => 3
```

- `tigasada` is a top-level namespace wrapper. Definitions inside become
  `module/name` globals; unqualified names inside the module resolve to that
  module first.
- Mutual recursion inside a module works. Other modules call in with
  `other/name`.
- Module names cannot contain `/`; nested modules are not supported.
- `(movoin "path")` resolves relative to the importing file first, then the
  CWD, then each directory in `MITA_PATH` (colon-separated). Imports are cached
  by canonical path, so the same file is compiled once. Circular imports are
  rejected with the full import chain.
- Directory loading uses top-level `movoin` forms as dependency edges. Add an
  explicit `movoin` for every sibling module you depend on; files without
  import edges remain lexicographically ordered.
- `(valomovo ...)` is accepted but visibility is not enforced.
- `samasada` inside a module is scoped to that module and callable outside as
  `module/name`. Unqualified calls inside the module prefer its own macro, then
  fall back to global macros.
- Modules are VM-only; tree and native do not support them.

### Macros (VM)

`samasada` defines a compile-time macro. Macro arguments are raw syntax trees,
not evaluated values; the macro body is evaluated in the tree interpreter and
returns the syntax tree to compile.

```lisp
(samasada twice (x) `(celi ,x ,x))
(sada ((f (muhe (n) (twice n)))))
(f 5)   ; => 10
```

- `platashato` (`` ` ``), `nyeplata` (`,`), and `nyeplatatomo` (`,@`) are
  supported in macro bodies.
- `samasada` is binder-hygienic for binders written literally in a quasiquote
  template. `muhe` formals, `zido` / `zidokuzi` / `zidodomu` bindings, local
  `sada` names, and `tigadala` pattern bindings are alpha-renamed together with
  their references. `nyeplata` / `nyeplatatomo` regions are left untouched, so
  user syntax passed to the macro is never captured.
- Free identifiers in a template still resolve at the use site, and syntax
  built programmatically (for example with `tiga`) is not renamed; use
  `(gensym)` when a macro must invent a name outside a quasiquote template.
- Macro definitions persist across files and REPL lines in the CLI.
- Macro bodies run in the tree interpreter and can call top-level `sada`
  helpers, including `odomu.mita` functions. They cannot call other macros.
- `kasi` / `nyekasi` / `kuzitomo` / `todo` are macros in `odomu.mita`, so they
  short-circuit. Their function definitions are retained for tree compatibility
  and first-class-value use.
- `platamuhe`, `untamovo`, and `untamovodala` are condition/restart macros in
  `odomu.mita`; they are VM-only.
- `zidotiga`, `zidotigakucha`, and `sadatiga` are `odomu.mita` macros built on
  `call-with-values`; they are VM-only because native code has no multiple
  values.
- `muhedala` is an `odomu.mita` arity-dispatched lambda macro
  (`case-lambda`): clauses are `(formals body ...)`, and an atom `formals`
  clause matches any arity. It expands to a variadic `muhe` using `apply` and
  is VM-only.
- `samasada` is top-level only. Macros cannot generate `sada` or `samasada`.
- A literal tail such as `(a nyeplata b)` is indistinguishable from the reader
  form `(a . ,b)`; avoid literal `nyeplata` / `nyeplatatomo` symbols in a
  dotted `platashato` tail.
- Runtime VM `platashato` is not implemented; using it outside a macro body is
  a compile error. The native backend expands macros before code generation.

### Conditions (VM)

```lisp
(upano value)
(platasi handler body)
(plataunta body cleanup)
```

- `upano` throws any MITA value.
- `platasi` runs `body`; on success it returns the body value, on error it calls
  the one-argument closure `handler` with the error value.
- `plataunta` runs `cleanup` whether `body` succeeds or fails. Cleanup's
  value is ignored; a cleanup error overrides the body error.
- Core VM/builtin errors are delivered to `platasi` as tagged lists:
  `(error <kind> "<message>")`, e.g. `(error division-by-zero "div 0")`.
  Inspect them with `lawa`/`kucha`. Explicit `upano` values keep their original
  type.
- `platasi` only catches language-level errors (`RuntimeError`, `mita::Error`,
  and explicit `upano`); internal Rust panics are rethrown. Syscall and FFI
  errors are normal `RuntimeError`s and are catchable.
- `(error? x)`, `(error-kind e)`, and `(error-message e)` inspect the
  `(error kind "message")` value.
- `(platamuhe body e handler)` is a convenience macro for
  `(platasi (muhe (e) handler) body)`.
- `(untamovodala body (name (arg ...) clause ...) ...)` establishes named
  restarts around `body` (`restart-case`).
- `(untamovo 'name arg ...)` invokes the nearest matching restart, unwinding to
  its `untamovodala` and running the clause body with the supplied arguments.
- An optional `(else body ...)` clause in `untamovodala` runs when no restart
  name matches.
- `(untazido name body ...)` is a named block; `(untamovo 'name value)` returns
  from the nearest matching block, giving `block`/`return-from` semantics.
- Globals, files, and sockets are not rolled back.
- `body` and `cleanup` are compiled as thunks; `handler` must evaluate to a
  one-argument closure. Captured locals follow M2 closure rules: `movo` inside
  the closure mutates the captured cell; the defining frame remains a snapshot.
- At top level, `movo` inside a `platasi`/`plataunta` thunk can define a fresh global;
  inside a function it still only updates an existing global.
- Conditions are supported in the VM and native backend; the tree interpreter
  does not support them. Named restarts are VM-only macros.
- The CLI prints runtime errors and continues the REPL instead of aborting.
- Uncaught runtime errors and raises include a `stack:` section with MITA
  function names and `line:col` call sites.
- The signal helper is named `raise_signal` (not `upano`) to avoid colliding
  with the condition form.

### Library functions (odomu.mita)

The `odomu` sources are embedded in the binary and loaded by the CLI at
startup. Build with `--features nyaodumo` to omit them. The explicit
`odomu.mita` loader remains available for source checkouts.

`odomu.mita` is a loader for `odomu/core.mita`, `odomu/macros.mita`,
`odomu/lib.mita`, and `odomu/seq.mita`. Run it from the project root (or make
the `odomu/` directory available via `MITA_PATH`).

* `lawakucha` cadr (car of cdr)
* `lawakuchakucha` caddr (car of cdr of cdr)
* `kuchakucha` cddr (cdr of cdr)
* `tiga` list constructor
* `tigamani` list length
* `si` map
* `valo` filter
* `mosi` reduce
* `tomo` append
* `domu` reverse
* `mito` assoc
* `odomu` member
* `untasi` last element
* `eleka` nth element
* `kuzitomo` logical and
* `todo` logical or
* `biat` logical not
* `ika` remove element
* `tigakundala` flatten list

Additional list/predicate/set functions:

* `nyasi` null predicate
* `upasi` consp predicate
* `unusi` atom predicate
* `tigasi` listp predicate
* `mitosi` find
* `elekasi` position
* `manisi` count
* `sadasi` copy list
* `kuchasi` subseq
* `tomosi` adjoin
* `tomotomo` union
* `lawatomo` intersection
* `kundalasi` set difference
* `movosi` subst
* `tigatomo` every
* `tigakucha` some
* `kasi` when
* `nyekasi` unless
* `inusi` prog1
* `indu` prog2

Multiple-value macros:

* `zidotiga` parallel multiple-value binding (`let-values`)
* `zidotigakucha` sequential multiple-value binding (`let*-values`)
* `sadatiga` top-level multiple-value definition (`define-values`)

Condition/restart macros:

* `platamuhe` body-first `platasi` (`handler-case`)
* `untamovodala` establish named restarts (`restart-case`)
* `untamovo` invoke a restart (`invoke-restart`)
* `muhedala` arity-dispatched lambda (`case-lambda`)
* `untazido` named block / early return (`block` / `return-from`)

Sequence helpers (`odomu/seq.mita`):

* `sitomo` map over one or more lists: `(sitomo celi '(1 2) '(10 20))` => `(11 22)`
* `mosiunta` right fold
* `tigatakekasi` / `tigadropkasi` take/drop while a predicate holds
* `tigadu` zip two lists into pairs
* `manitiga` numeric range: `(manitiga 0 5)` => `(0 1 2 3 4)`
* `tigamaplawa` map and discard nil results
* `sadaberusi` / `sadaberudomu` string map / string for-each

### Network library (odomu/net.mita)

* `net_listen` create a listening socket
* `net_accept` accept a connection
* `net_read` read from a socket
* `net_write` write to a socket
* `net_close` close a socket

HTTP helpers live in `odomu/http.mita`; load it after `odomu/net.mita`:

```bash
mita odomu/net.mita odomu/http.mita app.mita
```

### System library (odomu/sys.mita / odomu/signal.mita)

Process and syscall helpers are in `odomu/sys.mita`; signal handlers are in
`odomu/signal.mita`. Load them explicitly:

```bash
mita odomu/sys.mita odomu/signal.mita app.mita
mita sada odomu/sys.mita odomu/signal.mita app.mita -o app
```

```lisp
(getpid)                  ; process id
(getppid)
(getuid) (geteuid) (getgid) (getegid)
(kill pid sig)
(raise_signal sig)
(syscall nr a1 a2 a3 a4 a5 a6) ; raw Linux syscall, 1-7 args
(sys_exit code)           ; _exit, no cleanup
(sigaction sig handler flags)
```

`sigaction` uses asynchronous MITA callbacks:

```lisp
(sigaction 10 (muhe (sig) (sys_exit 42)) 0)
(raise_signal 10)
```

The handler runs in signal context. Keep it simple: avoid allocation, `beru`, list/string operations, and other non async-signal-safe work. In the VM, the handler runs in a separate VM built from the globals snapshot taken when `sigaction` was registered, so it does not see later global changes. Native handlers call the compiled closure directly. Use this for flags, `syscall`, `sys_exit`, and similar primitives.

Additional VM file helpers: `sys_read_file`, `sys_file_exists`, `sys_string_ends_with`. `sys_log` prints a plain log line without quoting strings, `sys_peer_addr` returns the client IP of an accepted socket, `sys_access_log` writes one Common Log Format access line, `sys_time_clf` formats local time for Common Log Format, and `sys_http_body_length` returns the response body size in bytes.

### Static file server example

`examples/fileserver.mita` is a complete static file server written in MITA:

```bash
mita odomu/http.mita odomu/http_tls.mita examples/fileserver.mita -- 8080 examples/public
```

Open <http://127.0.0.1:8080/>. For HTTPS, append a PEM certificate and key:

```bash
mita odomu/http.mita odomu/http_tls.mita examples/fileserver.mita -- \
  8443 examples/public cert.pem key.pem
# https://127.0.0.1:8443/
```
 It serves `examples/public/index.html` for `/`, maps other paths under the root, sends `text/css` for `.css`, and rejects `..` traversal. Each request is logged to stdout in Common Log Format:

```text
Server listening on 0.0.0.0:8080
127.0.0.1 - - [17/Nov/2026:15:48:58 +0800] "GET / HTTP/1.1" 200 540
127.0.0.1 - - [17/Nov/2026:15:48:58 +0800] "GET /style.css HTTP/1.1" 200 393
127.0.0.1 - - [17/Nov/2026:15:48:58 +0800] "GET /missing HTTP/1.1" 404 13
```

The native backend can build the same server:

```bash
mita sada odomu/http.mita odomu/http_tls.mita examples/fileserver.mita -o fileserver
./fileserver 8443 examples/public cert.pem key.pem
```

TLS works in both the VM and native backends on Linux. Text files only: binary files are decoded as lossy UTF-8.

### Pre-defined variables

* `da` True in boolean
* `nye` False in boolean; distinct from the empty list
* `nya` / `nil` empty list / nil value (the same value as `'()`)
* `unu` one, 1
* `du` two, 2
* `unudu` three, 3
* `dudu` four, 4
* `mani` five, 5

Top-level `(movo name value)` defines a global; inside a function it updates
an existing global and errors if the name is unbound.

### License
MITA is released under Sumeru Akademiya License.

### Special Thanks
This project is inspired by Rob Pike https://github.com/robpike/lisp

### TODO
- [ ] more easy example
- [ ] pretty mitalang.org
- [x] standard-library helpers (R12)
- [ ] complete manual in [Wiki](https://github.com/mitalang/mita/wiki/MITA-Programmer's-Manual)
- [ ] actual Automaton controll script (system call, io, GPIO)

### Reference
[1]. [LISP 1.5 Programmer's Manual](https://www.softwarepreservation.org/projects/LISP/book/LISP%201.5%20Programmers%20Manual.pdf)
