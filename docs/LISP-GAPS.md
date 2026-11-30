# MITA vs Other Lisp Dialects — Gap Review

**Date:** 2026-11-28  
**Reference revision:** `8f1dab6`  
**Scope:** the VM language is normative. The native backend is compared only
where noted. This review is about capability gaps, not conformance to any
existing standard.

## 1. Current snapshot

MITA is no longer a toy reader/evaluator. The VM now has:

- S-expression reader, Unicode strings and chars, float/rational/complex/bignum
  values, vectors, hash tables, bytevectors, and structs;
- lexical closures with shared mutable cells, variadic/optional/keyword
  parameters, tail calls, named let, `zidokuzi`, `zidodomu`, and pattern
  matching;
- binder-hygienic `samasada` macros with quasiquote and `gensym`;
- structured runtime errors with `platasi`/`plataunta`, plus a formal language
  specification in `docs/language-spec.md`;
- modules (`tigasada`), imports (`movoin`), canonical-path caching, cycle
  rejection, and directory loading in `movoin` dependency order;
- an embedded standard library (`odomu`) with a `nyaodumo` build opt-out;
- HTTP, non-blocking HTTP, HTTPS/TLS, sockets, process/syscall/signal helpers,
  JSON, POSIX regex, and a static file server;
- a register VM with a debugger, profiler, bytecode dump, tracer, formatter,
  minimal LSP, native cross-compilation, conservative GC, and package scaffolding.

That is a broad Lisp core. The remaining gaps are less about “does it have
lists and closures” and more about the macro system, condition system,
continuations, object model, package ecosystem, and native parity.

## 2. Cross-dialect comparison

Legend: ✅ comparable, ⚠️ partial, ❌ absent.

| Area | MITA | Common Lisp | Scheme R7RS | Clojure | Racket |
|---|---|---|---|---|---|
| Hygienic macros | ⚠️ binder hygiene for `samasada` templates; no `syntax-rules` | ❌ non-hygienic | ✅ `syntax-rules` | ✅ mostly hygienic | ✅ hygienic |
| Multiple values | ✅ `values`/`call-with-values`; `zidotiga`/`zidotigakucha`/`sadatiga` | ✅ `values`/`multiple-value-bind` | ✅ `values` | ⚠️ multiple arities, not values | ✅ |
| First-class continuations | ❌ | ❌ | ✅ `call/cc` | ❌ | ✅ |
| Conditions/restarts | ⚠️ `platasi`/`upano` + `untamovodala` restarts; no `handler-bind` | ✅ conditions + restarts | ⚠️ exceptions/libraries | ⚠️ exceptions | ✅ |
| Object system | ❌ structs only | ✅ CLOS | ❌ (records only) | ✅ protocols/multimethods | ✅ classes/mixins |
| Persistent/lazy collections | ❌ mutable vectors/hash | ❌ (library) | ❌ | ✅ persistent + lazy | ✅ immutable collections |
| Concurrency | ⚠️ fork-based `sys_spawn` | ⚠️ implementation-specific | ⚠️ libraries | ✅ atoms/refs/agents/STM | ✅ threads/places |
| Module/package system | ⚠️ `tigasada` + v2 `mita tiga` core | ✅ packages + ASDF/Quicklisp | ✅ libraries | ✅ namespaces + deps.edn | ✅ modules + package manager |
| Numeric tower | ⚠️ int/float/rational/complex/bignum, but fixed-width rationals | ✅ full tower | ✅ exact/inexact | ✅ ratios/bignums | ✅ full tower |
| Reader extensibility | ❌ no reader macros | ✅ | ⚠️ limited | ✅ tagged literals/reader | ✅ reader extensions |
| Native compilation | ⚠️ subset only | ✅ via implementations | ✅ via implementations | ❌ JVM | ✅ JIT/AOT |
| FFI | ⚠️ 0–2 int/string or 3–4 int args | ✅ full | ⚠️ implementation-specific | ✅ JNI | ✅ FFI |
| Tooling | ⚠️ debugger/LSP/formatter, v2 package core | ✅ mature | ⚠️ varies | ✅ mature | ✅ mature |

## 3. Where MITA is already competitive

- **Small, specified core.** The reader, evaluation rules, special forms,
  conditions, numeric rules, native subset, and CLI are written down in one
  implementation-derived spec.
- **Runtime breadth for its size.** TLS, HTTP, JSON, regex, sockets, files,
  processes, signals, and a static server are in the standard distribution.
- **Embedded library with an opt-out.** `odomu` is loaded automatically, but
  `cargo build --features nyaodumo` produces a minimal binary.
- **Deterministic batch loading.** Directory loading parses every file first,
  resolves `movoin` edges, loads dependencies first, and rejects cycles before
  execution.
- **Native cross-compilation.** x86_64, aarch64, and riscv64 Linux targets use
  MLIR/LLVM, with a documented subset and cross tests.
- **Diagnostics.** Source spans, `file:line:col` backtraces, a bytecode debugger,
  a tracer, a profiler, and a formatter exist today.

## 4. The largest gaps

### P0 — ecosystem and delivery blockers

1. **Package manager core exists, but the ecosystem workflow is incomplete.**
   `mita tiga` now has a v2 S-expression manifest, transitive resolution to one
   version per package, SHA-256 checksums, a v2 lock graph, path dependencies,
   and `index/<name>` + `packages/<name>/<version>/` registries. Still missing:
   sparse HTTP index, offline/frozen modes, `add/remove/tree/vendor`, a
   publish/search flow, and a registry server story. `tomo` pins existing
   versions and `movo` updates them; `tigasi` lists the lock. This remains the
   largest ecosystem gap relative to Cargo, Go modules, Quicklisp, and Racket.

2. **Native parity is narrow.**
   The native backend now supports floats, chars, vectors, bytevectors, hash
   tables, structs, and ports, but not rationals, complex numbers, bignums,
   `movoin`, `tigadala`, `zidodomu`, or modules. A full application can run in
   the VM and still be impossible to ship natively.

3. **Module dependencies are explicit only.**
   Directory loading understands `movoin` edges. It does not infer that one
   module calls a function defined in another without an import. The standard
   library modules still rely on explicit load order because native builds
   cannot use `movoin`. The next step is either symbol-level dependency
   inference or a dependency manifest that native builds can ignore.

4. **Windows/macOS are compile targets, not runtime targets.**
   `cargo check --all-targets` passes, but Unix-only builtins are stubs. There
   is no Windows socket/TLS runtime parity.

### P1 — language expressiveness

1. **Macro hygiene.** `samasada` now alpha-renames binders introduced by
   quasiquote templates, which prevents a macro's temporary names from
   capturing user syntax. Still missing: `syntax-rules`, syntax objects, and
   renaming of free identifiers at the definition site.

2. **Multiple values.** `values` and `call-with-values` are implemented, along
   with `values->list`, `list->values`, and the Hilichurlian binding forms
   `zidotiga` (parallel), `zidotigakucha` (sequential), and `sadatiga`
   (top-level definition).

3. **Conditions and restarts.** `platasi`/`upano` covers unwinding handlers,
   and `untamovodala`/`untamovo` add named restarts with arguments and `else`
   clauses. Still missing: `handler-bind` (pre-unwind handlers), condition
   objects with slots, and restart introspection.

4. **Object model.** Structs are positional and mutable but have no
   inheritance, generics, protocols, or multimethods. Clojure/Racket/CL all
   offer a higher-level abstraction.

5. **Numeric completeness.** Rational components are `i64`, complex parts are
   `f64`, and there are no exact/inexact conversions, `gcd`/`lcm`, rational
   printing controls, or full numeric-tower operations.

6. **Persistent/lazy collections.** MITA has mutable vectors/hash tables and
   immutable conses, but no persistent collections, lazy sequences, sets, or
   sorted maps. Clojure and Racket are far ahead here.

7. **Reader extensions.** No vector/hash literals, radix literals, `#;` datum
   comments, datum labels, or user-defined reader macros. The reader is small
   and predictable, but not extensible.

### P2 — ergonomics and tooling

- `loop`, `tagbody`/`go`. (`case-lambda` is available as `muhedala`,
  `let-values`/`define-values` as `zidotiga`/`sadatiga`, and
  `block`/`return-from` as `untazido`/`untamovo`.)
- Proper `dynamic-wind`/continuation-aware cleanup (current `plataunta` is not
  continuation-aware).
- CLI test runner (the in-language `dadasada` runner already exists).
- LSP indexing of closed files on disk (open documents are indexed).
- FFI callbacks, structs, and buffers (0–2 mixed and 3–4 integer arguments are
  supported).
- Unicode normalization.
- Standard-library coverage comparable to Quicklisp/Clojure contrib/Racket.
- Threads/STM/agents or a documented concurrency model beyond `fork`.

## 5. Deliberate differences, not necessarily gaps

- Cons pairs are immutable; mutable state uses vectors, hash tables, or structs.
- Only `da` is true in condition contexts.
- CLI keywords are Hilichurlian by design.
- Native installation avoids Cargo-style build scripts and arbitrary install
  hooks; this is a security choice, not an oversight.
- The package manager is intended to use a static index/archive registry rather
  than execute package code at install time.

## 6. Recommended next slices

1. **Package manager v2**: transitive resolution, lockfile graph, checksums,
   sparse index, `--locked`/`--offline`, then `add/remove/update/tree/vendor`.
2. **Native core parity**: floats, chars, vectors, hash tables, bytevectors,
   structs, and ports; then `movoin`/module integration.
3. **Module dependency manifest**: make standard-library dependencies explicit
   without breaking native builds, then allow symbol-level inference only where
   it is unambiguous.
4. **Conditions/restarts or an object/protocol layer**: pick one; both are large,
   but CLOS-like generics or protocols would change library design more.

## 7. Bottom line

MITA now has a credible Lisp runtime and a stronger delivery story than most
small Lisps: a formal spec, embedded standard library, HTTP/TLS, native cross
targets, debugger/profiler, and deterministic module loading. Relative to
Common Lisp, Scheme, Clojure, and Racket, the largest remaining gaps are
**full macro hygiene (syntax-rules/syntax objects), full conditions/continuations, an object
system, package management, and native coverage** — in that order of language
impact, with package management and native parity as the main adoption blockers.
