# MITA Language Specification

**Revision:** 2026-11-23  
**Reference implementation:** `mita` 0.1.0, register VM  
**Status:** stable language specification for the VM; native coverage is
normative only for the subset listed in §14.

MITA is a dynamically typed Lisp dialect with Hilichurlian surface syntax. It
is implemented by a register-based bytecode VM, a native MLIR/LLVM backend,
and a legacy tree interpreter. The VM is the normative reference. Where the
tree interpreter or native backend differs, this document says so explicitly.

The key words **MUST**, **MUST NOT**, **SHOULD**, and **MAY** describe
conformance requirements.

## 1. Scope and conformance

A conforming VM implementation MUST implement:

- the reader and data model in §2–§4;
- evaluation, lexical scope, cells, closures, and tail calls in §5;
- every special form in §6 and the numeric rules in §10;
- the core builtins and `odomu.mita` library surface in §12;
- runtime errors and conditions in §13.

The native backend implements a subset. Code that uses unsupported native
constructs is rejected at build time or produces a clear runtime error; see
§14. The legacy tree interpreter is not normative and does not implement
capturing closures, modules, `dalasi`, `tigadala`, or the complete standard
library.

## 2. Source text and lexical grammar

Source files are UTF-8 text. The reader is case-sensitive.

### 2.1 Whitespace and comments

Whitespace is space, tab, carriage return, and newline. It separates tokens.

Comments:

- `;` starts a line comment and runs to the end of the line.
- `#| ... |#` is a block comment. Block comments nest.

Comments are whitespace and MAY appear anywhere between tokens.

### 2.2 Tokens

The reader recognizes:

- parentheses `(` and `)`;
- the dotted-pair marker `.` when it appears as a standalone token;
- quote prefixes `'`, `` ` ``, `,`, and `,@`;
- symbols;
- integer and float literals;
- string literals;
- character literals;
- `#|` block comments.

Symbols may contain letters, digits, `_`, `&`, `-`, `?`, `!`, `*`, `/`,
`<`, `>`, and `=`. A symbol may not begin with a digit; a token that begins
with a digit is read as a number. `.` is reserved for dotted pairs. Symbols
are case-sensitive.

The following names are predefined constants, not general variables:

| Name | Value |
|---|---|
| `da` | true |
| `nye` | false |
| `nya`, `nil` | empty list / nil |
| `unu` | 1 |
| `du` | 2 |
| `unudu` | 3 |
| `dudu` | 4 |
| `mani` | 5 |

A definition with one of these names is permitted, but expressions using
the name still yield the predefined constant.

### 2.3 Numbers

```text
integer  = [ "+" | "-" ] digit { digit } ;
float    = [ "+" | "-" ] digit { digit } "." digit { digit } ;
```

Integers are signed 64-bit values. Floats use IEEE-754 binary64. Exponent
notation and hexadecimal integer literals are not part of the reader.

Larger exact integers are constructed with `(bigint "...")`; exact rationals
with `(ratio n d)`; complex values with `(complex real imag)`. These three
types do not have reader literals.

### 2.4 Strings

Strings are delimited by `"`. The escapes are:

| Escape | Result |
|---|---|
| `\n` | newline |
| `\t` | tab |
| `\r` | carriage return |
| `\0` | NUL |
| `\\` | backslash |
| `\"` | double quote |
| `\other` | `other` (unknown escapes preserve the character) |

Strings are immutable Unicode scalar sequences. A string may contain embedded
NUL characters.

### 2.5 Characters

Characters use `#\` syntax:

```lisp
#\a #\space #\newline #\tab #\return #\nul #\backslash #\x41
```

`#\xNN` reads a Unicode scalar from hexadecimal digits. A single character
after `#\` is accepted as-is. `char->integer` and `integer->char` convert
between characters and Unicode scalar values.

### 2.6 Quote syntax

The reader rewrites:

| Surface | Datum |
|---|---|
| `'x` | `(plata x)` |
| `` `x `` | `(platashato x)` |
| `,x` | `(nyeplata x)` |
| `,@x` | `(nyeplatatomo x)` |

`platashato` is evaluated only during macro expansion. Using it at runtime in
the VM is a compile error.

## 3. Reader and datum grammar

The reader accepts zero or more datums. A program is a sequence of datums;
top-level datums are evaluated in order.

```ebnf
program     = { datum } ;
datum       = list | atom | prefixed ;
list        = "(" [ datum { datum } [ "." datum ] ] ")" ;
prefixed    = "'" datum | "`" datum | "," datum | ",@" datum ;
atom        = symbol | integer | float | string | character ;
symbol      = symbol-initial { symbol-character } ;
```

A proper list is a chain of conses ending in `nil`. A dotted list ends in any
other datum. The reader does not create vector, hash-table, bytevector, or
struct literals; use the corresponding builtin constructors.

## 4. Values and types

MITA values are dynamically typed.

| Type | Description | Main constructors |
|---|---|---|
| nil | empty list / false in condition contexts | `nil`, `nya`, `'()` |
| bool | `da` / `nye` | literals |
| number | signed 64-bit integer | integer literals, arithmetic |
| float | IEEE-754 binary64 | float literals |
| rational | exact normalized `n/d` | `ratio` |
| complex | `a+bi` with binary64 components | `complex` |
| bignum | arbitrary-precision integer | `bigint` |
| char | one Unicode scalar | `#\a` |
| string | immutable Unicode text | `"..."` |
| symbol | immutable name; equality is by text | identifiers, `string->symbol` |
| cons | immutable pair | `upa` |
| vector | mutable indexed sequence | `vector`, `make-vector` |
| mitotiga (hash table) | mutable key/value map | `mitotiga` |
| bytevector | mutable byte sequence | `bytes`, `make-bytes` |
| struct | named mutable record | `make-struct` |
| port | string/file input or output | port constructors |
| closure | user function plus captured cells | `muhe`, `sada` |
| builtin | primitive function value | builtin name |
| values | zero or more results | `values` |

### 4.1 Truthiness

Condition contexts are the tests of `ka`, `dala`, `domusi`, and `zidodomu`,
plus `kasi`, `nyekasi`, and the logical macros. **Only `da` is true.** `nye`,
`nil`/`nya`, numbers, strings, lists, and every other value are false in those
contexts. `dalasi` is not a truthiness context: it dispatches on equality.
`tigadala` dispatches on pattern matching.

This differs from many Lisps and MUST be preserved.

### 4.2 Equality

`shato` is structural equality:

- `nil` and `nya` are equal.
- Symbols compare by text; characters and booleans compare by value.
- Numbers and floats compare numerically; `(shato 1 1.0)` is `da`.
- Rationals compare exactly with integers and other rationals. Bignums
  compare exactly with integers and other bignums when representable; a
  bignum paired with a float or rational is compared through `f64`.
- Complex values compare component-wise. A complex value with zero imaginary
  part compares equal to the corresponding real number.
- Strings compare by contents.
- Conses, vectors, and bytevectors compare recursively.
- Hash tables and structs compare by identity.
- Ports compare by identity.
- Closures and builtins are **never** equal under `shato`, even when the two
  operands are the same object. Use `function-name` or another explicit test
  if identity matters.

`nyeshato` is the negation of `shato`.

### 4.3 Immutability

Cons pairs are immutable. There is no `set-car!` or `set-cdr!`. Use vectors,
structs, or hash tables for mutable state. Strings are immutable. Symbols are
immutable names and are compared by text, not by object identity.

## 5. Evaluation model

### 5.1 Top level

Top-level datums are evaluated in order. The last top-level result is printed
by the CLI. A top-level `movo` defines a global. Top-level `sada`,
`samasada`, `tigasada`, `movoin`, and `valomovo` have special handling.

### 5.2 Lexical scope and cells

`muhe` creates a closure over the lexical environment where it is evaluated.
Parameters and named locals are stored in shared cells. The defining frame,
sibling closures, and nested closures observe the same `movo` updates.

Free global variables are not captured by value; they are looked up when
evaluated, so later global definitions are visible unless shadowed.

### 5.3 Evaluation order

Evaluation order is part of the language semantics:

- For an ordinary call with a symbol head, arguments are evaluated
  left-to-right. Resolving the symbol has no side effects.
- For a dynamically computed head, `((f) arg ...)`, all arguments are
  evaluated left-to-right **first**, then the head expression is evaluated and
  called.
- `muhemovo` evaluates its target **first**, then its arguments left-to-right.
- `ka` evaluates the test, then exactly one branch. `dala` evaluates tests in
  clause order. `zido` evaluates its bindings in source order (see §5.5).
  `zidodomu` evaluates its step expressions before assigning any of them.

### 5.4 Tail calls

Calls in tail position reuse the current VM frame. This includes tail calls in
lambda bodies, `ka` branches, the final form of `in`, `zido` and `zidokuzi`
bodies, the selected `dala` and `tigadala` branch, `zidodomu` result forms, and
`muhemovo`.

`dalasi` clause bodies are compiled as non-tail calls in the current
implementation, so a loop written only through `dalasi` clauses can grow the
stack. Deep tail-recursive loops that use the forms above MUST NOT grow the
stack.

### 5.5 Definitions versus bindings

- `(zido ((x expr) ...) body)` creates lexical bindings with `let*` order:
  initializers are evaluated left-to-right, and each initializer can see the
  bindings introduced to its left. The body is evaluated after all bindings.
- `(zidokuzi ((x expr) ...) body)` allocates all cells before evaluating any
  initializer. It supports self-reference and mutual recursion.
- `(zido name ((x expr) ...) body)` is named `let`: a recursive local function
  called immediately.
- `(sada ...)` at top level or inside an `in` body defines functions.
- `(movo x expr)` updates the nearest lexical binding, an upvalue cell, or an
  existing global. At top level, a new global is created. Inside a function, a
  name that is neither local, upvalue, nor an existing global raises
  `undefined-variable`. Multiple `var expr` pairs are allowed; the result is
  the last value.

### 5.6 Destructuring

`zido` binding positions support list and dotted patterns:

```lisp
(zido (((a b) '(1 2))) (vector a b))   ; => #(1 2)
(zido (((a . rest) '(1 2 3))) rest)          ; => (2 3)
```

Missing elements bind to `nil`. Destructuring operates on ordinary lists;
`(values ...)` is for multiple-value returns and is consumed by
`call-with-values` and the `zidotiga` family.

### 5.7 Multiple values

`(values ...)` returns zero, one, or more values. A single value is returned
directly; zero or multiple values are wrapped in a `values` object.
`(call-with-values producer consumer)` calls a zero-argument producer and
applies `consumer` to the produced values. `values->list` and `list->values`
convert between the two representations.

`odomu.macros` provides the Hilichurlian binding forms:

```lisp
(zidotiga (((a b) producer) ...) body)       ; parallel (let-values)
(zidotigakucha (((a b) producer) ...) body)   ; sequential (let*-values)
(sadatiga (name ...) producer)                ; top-level (define-values)
```

`zidotiga` evaluates every producer before making any bound name visible.
`zidotigakucha` binds each clause before evaluating the next producer.
`sadatiga` is a top-level definition form: it defines its names as globals
from the values produced by one expression.

`values` objects are not conses; using one in a single-value context that
expects a number, string, or list raises a type error.

## 6. Special forms

The following forms are reserved and cannot be shadowed or redefined as macros.

### 6.1 `plata` — quote

```lisp
(plata datum)
```

Returns `datum` without evaluating it. `'datum` is reader sugar.

### 6.2 `platashato`, `nyeplata`, `nyeplatatomo` — quasiquote

```lisp
(platashato template)
(nyeplata expr)
(nyeplatatomo expr)
```

Supported in macro bodies during expansion. `nyeplata` inserts a value and
`nyeplatatomo` splices a proper list. Runtime VM quasiquote is rejected.

### 6.3 `ka` — conditional

```lisp
(ka test then-expr else-expr)
```

Evaluates `test`; if it is `da`, evaluates `then-expr`; otherwise evaluates
`else-expr`. `else-expr` is optional and defaults to `nil`. Extra arguments
after the else branch are ignored by the current implementation.

### 6.4 `dala` — conditional clauses

```lisp
(dala
  (test1 body1 ...)
  (test2 body2 ...)
  (else body3 ...))
```

Clauses are tried in order.

- A test clause is true only when its first element evaluates to `da`.
- On a true test, a test clause evaluates **only its first body form**. Use
  `in` to sequence several forms. If a test clause has no body form, the VM
  evaluates the whole clause as a zero-argument call, which normally raises a
  type or `undefined-function` error. Always supply at least one body form.
- An `(else body ...)` clause evaluates all of its body forms in order, like
  `in`.
- A bare atom is a default value in any position. A quoted expression is a
  default only in final position; a quoted clause in a non-final position
  never matches.
- The final clause is an implicit else: if its test fails, the entire clause
  is evaluated as an expression. For example,
  `(dala ((shato 1 2) 'no) (celi 1 2))` returns `3`, because the final
  clause is evaluated as the call `(celi 1 2)`. A final clause whose head is
  not callable, such as `(nye 1)`, raises an error instead of returning
  `nil`.

If no clause is selected, the result is `nil`.

### 6.5 `in` — sequencing

```lisp
(in expr1 expr2 ... exprN)
```

Evaluates forms left-to-right and returns the last value. Empty `in` returns
`nil`. A `sada` form appearing in an `in` body introduces an internal,
mutually recursive definition block; the definitions are scoped to the
remaining forms of that `in`.

### 6.6 `zido` — let and named let

```lisp
(zido ((var init) ...) body)
(zido name ((var init) ...) body)
```

Creates lexical bindings in `let*` order: each initializer can refer to
earlier bindings of the same `zido`. `body` is one form; use `in` for multiple
forms. Binding positions may be patterns (see §5.6). Named let is recursive
and tail-call optimized.

### 6.7 `zidokuzi` — recursive let

```lisp
(zidokuzi ((var init) ...) body)
```

Allocates all binding cells first, then evaluates the initializers in source
order. Every binding name is visible while its initializer runs; bindings
whose initializer has not yet completed hold `nil`. Supports self-reference
and mutual recursion.

### 6.8 `domusi` — while loop

```lisp
(domusi test body)
```

Repeats `body` while `test` evaluates to `da`. Returns `nil`. `body` is one
form; use `in` for sequencing.

### 6.9 `zidodomu` — C-style loop

```lisp
(zidodomu
  ((var init step) ...)
  (test result ...)
  body ...)
```

Evaluates initializers left-to-right; each initializer can see bindings
introduced to its left. Then repeatedly:

1. evaluates `test`; if it is not `da`, returns the last `result` form or
   `nil`;
2. evaluates body forms;
3. evaluates all step expressions against the previous iteration;
4. assigns all step values.

### 6.10 `dalasi` — case dispatch

```lisp
(dalasi key
  ((datum ...) body ...)
  ...
  (else body ...))
```

Evaluates `key` once. Each datum is a literal or a quoted literal and is
compared with the key using structural equality. A matching clause evaluates
**only its first body form**; use `in` to sequence several forms. An
`(else body ...)` clause and a bare expression (for example `'fallback`) are
defaults; an `else` default also evaluates only its first body form. A bare
default may appear anywhere. If no clause matches, the result is `nil`.

### 6.11 `tigadala` — pattern matching

```lisp
(tigadala key
  (pattern body ...)
  ...
  (else body ...))
```

Evaluates `key` once and tries patterns in order. Patterns:

| Pattern | Meaning |
|---|---|
| `_` | wildcard, always matches |
| literal atom | matches by `shato`: number, float, char, string, and the predefined constants (`da`, `nye`, `nil`, `nya`, `unu`, `du`, `unudu`, `dudu`, `mani`) |
| `(plata datum)` | quoted literal |
| symbol | binds the value to a new lexical variable |
| `(? name)` | binds and matches anything |
| `(? name subpattern)` | binds, then matches the same value against `subpattern` |
| `(p1 p2 ...)` | proper-list pattern |
| `(p1 p2 . rest)` | dotted-list pattern |

A clause that is a bare atom or `nil`, or whose head is `else` or `plata`, is
a default and ends dispatch. A top-level `(plata datum)` clause therefore
returns the quoted datum; to match a quoted value, put `(plata datum)` inside
a clause: `((plata foo) body)`. Pattern bindings are clause-local. No match
returns `nil`. Clause bodies sequence like `in` and are in tail position.

### 6.12 `movo` — assignment

```lisp
(movo var expr)
(movo var1 expr1 var2 expr2 ...)
```

Updates the nearest lexical binding, upvalue cell, or existing global. A
top-level `movo` defines a new global. Inside a function, assigning a name that
is not local, upvalue, or already global raises `undefined-variable`. The
result is the last assigned value.

### 6.13 `muhe` — lambda

```lisp
(muhe (param ...) body ...)
(muhe (a b . rest) body ...)
(muhe args body ...)
(muhe (a &kucha b) body ...)
(muhe (a &tiga rest) body ...)
(muhe (a &sama key1 key2) body ...)
```

- Fixed parameters are bound from the left. A fixed lambda must receive
  exactly its fixed arity; otherwise the call raises an `arity` error.
- Dotted `. rest` or `&tiga rest` binds remaining arguments as a list. `&tiga`
  must be the last formal and cannot be combined with `&sama`.
- A single atom formal `(muhe args ...)` binds the entire argument list to
  `args` and has minimum arity 0; the empty call binds `args` to `nil`.
- `&kucha` starts optional parameters. Missing optionals bind to `nil`. A
  dotted rest may follow the optional parameters.
- `&sama` starts keyword parameters and makes the lambda variadic with the
  fixed parameters still required. Callers pass `&name value` pairs after the
  positional arguments. Missing keys bind to `nil`; unknown keys are ignored.
  An odd keyword list raises a `keyword-args` error. Keyword formals must end
  the formal list.
- A leading string followed by at least one more body form is a docstring;
  it is retrievable with `function-doc`.
- Multiple body forms are evaluated in order and return the last value.

### 6.14 `muhemovo` — call a function value

```lisp
(muhemovo target arg ...)
```

Evaluates `target` first, then arguments left-to-right, and calls the target.
The target is an ordinary expression: a closure, a builtin value (builtins are
also globals), or a symbol that is resolved through the global table at call
time. A missing symbol target raises `undefined-function`. Tail position
reuses the frame.

### 6.15 `sada` — function definition

```lisp
(sada ((name lambda) ...))
```

Top-level form. The argument is a single list of `(name lambda)` pairs; each
`lambda` is normally `(muhe (params...) body...)`. The names become globals.
A `sada` inside an `in` body defines internal, mutually recursive functions
scoped to the remaining forms of that `in`. A `sada` nested inside a lambda or
generated by macro expansion is rejected.

### 6.16 `sama` — type hint or declaration

```lisp
(sama tag expr)
(sama ((tag var ...) ...))
```

`(sama tag expr)` evaluates `expr`; the tag is erased at runtime.
`(sama ((tag var ...) ...))` is a declaration and returns `nil`. Tags are
validated syntactically but values are not checked. Valid tags are `mani`,
`sadaberu`, `da`, `unusi`, `upa`, `nya`, `muhe`, `beru`, and `todo`.

### 6.17 `samasada` — macro definition

```lisp
(samasada name formals body ...)
```

Defines a binder-hygienic compile-time macro. Macro arguments are raw syntax
trees. The macro body is evaluated in the tree interpreter and must return a
syntax tree. Multiple body forms are sequenced like `in`.

Binders written literally in a quasiquote template are alpha-renamed together
with references to them in the same template: `muhe` formals, `zido`,
`zidokuzi`, and `zidodomu` bindings, local `sada` names, and `tigadala`
pattern bindings. `nyeplata` and `nyeplatatomo` regions are opaque, so user
syntax passed as a macro argument is never renamed. Free identifiers in a
template continue to resolve at the use site, and syntax built by calling list
constructors at expansion time is not renamed.

Macros are top-level or module-scoped; they cannot be nested inside a lambda
or another macro body. A macro body may call top-level `sada` helpers and
`odomu.mita` functions, but macro calls inside a macro body are not expanded.
`gensym` is available for manual hygiene. A macro name may not shadow a
reserved special form. Expansion is limited to 128 nested expansions; deeper
recursion is an error.

### 6.18 `platasi` — guard

```lisp
(platasi handler body)
```

Evaluates `handler` (a one-argument closure), then `body`. On success returns
the body value. On a language-level error, calls `handler` with the error
value. Internal Rust panics are not caught. Runtime errors are represented as
`(error kind "message")`; explicit `upano` values retain their type.

### 6.19 `plataunta` — cleanup protection

```lisp
(plataunta body cleanup)
```

Runs `body`, then always runs `cleanup`. Cleanup's value is ignored. A cleanup
error overrides a body error; otherwise a body error is re-raised.

### 6.20 `upano` — raise

```lisp
(upano value)
```

Raises `value` to the nearest `platasi`/`plataunta`. The value may be any MITA
value. Uncaught raises abort the program with a stack trace.

### 6.21 `tigasada` — module namespace

```lisp
(tigasada name
  definition ...)
```

Top-level form. Definitions inside become globals named `name/...`.
Unqualified names inside the module resolve to the module first. Module names
must not contain `/`; nested modules are unsupported.

### 6.22 `movoin` — import

```lisp
(movoin "path")
```

Top-level form. An absolute path is used directly. A relative path is tried
against the importing file's directory first, then the current directory, then
each `MITA_PATH` directory (colon-separated) from left to right. Imports are
cached by canonical path and compiled once. Circular imports are rejected with
the full import chain. Imported definitions enter the current namespace; at top
level they are globals, and inside `tigasada` they receive the module prefix.
Modules are VM-only.

### 6.23 `valomovo` — export declaration

```lisp
(valomovo name ...)
```

Accepted for source compatibility. Visibility is not currently enforced.

## 7. Macros

Macros are expanded before special-form dispatch.

- Macro arguments are unevaluated syntax trees.
- `platashato`, `nyeplata`, and `nyeplatatomo` are available inside macro
  bodies.
- Macros are binder-hygienic: binders introduced literally by a quasiquote
  template are alpha-renamed with their references, without capturing user
  syntax. Free identifiers and programmatically constructed syntax are not
  renamed; use `(gensym)` for those cases.
- `samasada` is top-level or module-scoped; its name cannot be a reserved
  special form.
- Macros persist across files and REPL lines in one CLI session.
- A macro body is evaluated by the tree interpreter. It can call top-level
  `sada` helpers and `odomu.mita` functions, but it cannot expand another
  macro.
- Expansion depth is limited to 128 nested expansions.
- The native backend expands macros before code generation; nested
  `samasada` remains unsupported.

## 8. Modules and imports

`tigasada` creates a namespace. `movoin` imports a file. The module system is
VM-only.

Import lookup order:

1. an absolute path, used as-is;
2. a path relative to the importing file's directory;
3. a path relative to the current working directory;
4. each directory in `MITA_PATH`, left to right.

The import cache key is the canonical path. A circular import raises a clean
error naming the cycle. Missing imports raise a clean error listing the
searched paths.

Directory loading uses `movoin` forms as dependency edges and loads
dependencies before dependents. Files without import edges remain in
lexicographic order.

## 9. Conditions and errors

Runtime errors are delivered to `platasi` as tagged lists:

```lisp
(error kind "message")
```

Accessors are `error?`, `error-kind`, and `error-message`. The VM uses these
error kinds: `arity`, `division-by-zero`, `domain`, `error`, `ffi`, `format`,
`index`, `io`, `json`, `key`, `keyword-args`, `overflow`, `platform`, `port`,
`raise`, `range`, `read`, `regex`, `sandbox`, `tls`, `type`,
`undefined-function`, and `undefined-variable`.

- `upano` raises any value.
- `platasi` catches language-level errors and explicit raises. Its handler
  must be a one-argument closure; a different arity raises an `arity` error
  before the body runs.
- A handler receives `(error kind "message")` for runtime errors and the
  original value for an explicit `upano`.
- `plataunta` runs cleanup on success and failure.
- Uncaught errors print `kind: message` and a `stack:` section with function
  names and `line:col` call sites.
- The debugger additionally shows `file:line:col` for pauses and backtraces.
- `platamuhe` is an `odomu.mita` macro:
  `(platamuhe body var handler)` expands to
  `(platasi (muhe (var) handler) body)`.
- `untamovodala` establishes named restarts around a body:
  `(untamovodala body (name (arg ...) clause ...) ...)`.
- `untamovo` invokes the nearest restart with a matching name:
  `(untamovo 'name arg ...)`. It unwinds to the corresponding
  `untamovodala`, runs that clause with the supplied arguments, and returns the
  clause value.
- An `(else body ...)` clause runs when no name matches. Without `else`, an
  unmatched invocation continues unwinding.
- Restarts are dynamic-exit only: they unwind to the restart point and do not
  re-enter the abandoned computation. They are VM-only; the native backend does
  not implement the `untamovodala`/`untamovo` macros.
- `untazido` is an `odomu.mita` named block:
  `(untazido name body ...)`. `(untamovo 'name value)` returns from the nearest
  matching block, providing `block`/`return-from` semantics.
- `muhedala` is an `odomu.mita` arity-dispatched lambda:
  `(muhedala ((a) body ...) ((a b) body ...) (args body ...))`. Fixed clauses
  match their exact arity, dotted clauses match at least their fixed count, and
  an atom `formals` clause matches any remaining arity. It expands to a
  variadic `muhe` using `apply`; it is VM-only.

## 10. Numeric semantics

### 10.1 Promotion

| Operands | Result |
|---|---|
| two integers | exact integer |
| any float | float |
| rational with int/rational | rational |
| complex with any real type | complex |
| bignum with int/bignum | exact bignum |
| bignum with rational/float | float |
| bignum with complex | complex |

Integer operations are checked; overflow raises an `overflow` error. Bitwise
operations (`logand`, `logior`, `logxor`, `lognot`, `ash`) operate on the low
64 bits.

`gusha` on two integers truncates toward zero. Unary `gusha` returns a float
reciprocal unless the operand is rational or complex, in which case it returns
an exact rational or complex result.

Rationals and complex numbers are constructed with `ratio` and `complex`;
bignums with `bigint`. They have no reader literal syntax.

### 10.2 Printing

- Integers: decimal.
- Floats: Rust shortest round-trip representation (`1.5`, `3.0`).
- Rationals: `n/d`, or `n` when the denominator is 1 after normalization.
- Complex: `a+bi`, `a-bi`, `i`, `-i`, `2i`, or a real value when the imaginary
  part is zero.
- Bignums: decimal.

`number->string` is not identical to the printer. It formats rationals as
`n/d` even when the denominator is 1, and formats complex values as
`re+imi` with an explicit sign and an explicit imaginary part, for example
`(number->string (complex 2 0))` returns `"2+0i"`.

Division by zero for integer, rational, float, or complex operands raises
`division-by-zero`; floating-point division does not produce infinities or
NaN.

## 11. Strings, characters, and bytevectors

### 11.1 Strings

Strings are immutable Unicode scalar sequences. `string_length` counts
characters, `string_ref` returns a `Char`, and `substring` uses character
indices. `string->list` returns a list of chars; `list->string` accepts chars
or strings. `string-append` concatenates strings/symbols.

`string-normalize` applies Unicode NFC/NFD/NFKC/NFKD normalization; the form
defaults to `nfc`. `display` is human-readable (raw strings/chars). `write` and `beru` use the
machine-readable printer (quoted/escaped strings, `#\a`); `beru` adds a
trailing newline, `write` does not. `format` supports `~a`, `~s`, `~d`, `~x`,
`~o`, `~b`, `~c`, `~~`, and `~%`; width/precision and other directives raise a
`format` error.

### 11.2 Characters

`char?`, `char->integer`, `integer->char`, `char-alphabetic?`,
`char-numeric?`, `char-whitespace?`, `char-upper-case?`,
`char-lower-case?`, `char-upcase`, and `char-downcase` are available.

### 11.3 Bytevectors

Bytevectors are mutable sequences of bytes in the range 0–255. They print as
`#u8(...)` and compare structurally.

## 12. Standard library

### 12.1 Core builtins

Arithmetic and numeric:

| Function | Meaning |
|---|---|
| `celi`, `lata`, `kuzi`, `gusha` | addition, subtraction, multiplication, division |
| `shato`, `nyeshato` | structural equality / inequality |
| `aba`, `unta`, `abashato`, `untashato` | ordering |
| `abs`, `mod`, `max`, `min` | numeric helpers |
| `floor`, `ceiling`, `truncate`, `round` | rounding |
| `expt`, `sqrt`, `random` | powers, roots, PRNG |
| `zerop`, `plusp`, `minusp`, `evenp`, `oddp`, `numberp` | predicates |
| `ratio`, `rational?`, `numerator`, `denominator` | exact rationals |
| `complex`, `complex?`, `real-part`, `imag-part`, `conjugate` | complex numbers |
| `bigint`, `bignum?` | arbitrary-precision integers |
| `logand`, `logior`, `logxor`, `lognot`, `ash` | bitwise operations |

Lists and predicates:

| Function | Meaning |
|---|---|
| `lawa`, `kucha`, `upa` | car, cdr, cons |
| `upasi`, `unusi`, `nyasi` | cons/atom/nil predicates |
| `tigasi` | list predicate (`odomu`) |
| `tiga` | list constructor (`odomu`) |
| `tigamani` | length (`odomu`) |
| `si` | single-list map (`odomu`) |
| `sitomo` | multi-list map (`odomu/seq`) |
| `valo` | filter (`odomu`) |
| `mosi`, `mosiunta` | left/right fold (`odomu`) |
| `tomo` | append (`odomu`) |
| `domu` | reverse (`odomu`) |
| `mito`, `odomu` | assoc/member (`odomu`) |
| `untasi`, `eleka` | last/nth (`odomu`) |
| `ika`, `tigakundala` | remove/flatten (`odomu`) |
| `tigatakekasi`, `tigadropkasi` | take/drop while (`odomu/seq`) |
| `tigadu`, `manitiga` | zip/range (`odomu/seq`) |
| `tigamaplawa` | map and discard nil (`odomu/seq`) |

Strings, chars, vectors, hash tables, bytes, structs, ports, JSON, regex,
files, processes, networking, GC, FFI, concurrency, and TLS builtins are
listed in Appendix D and in `README.md`.

### 12.2 `odomu.mita` library

`odomu.mita` loads `odomu/core.mita`, `odomu/macros.mita`, `odomu/lib.mita`,
and `odomu/seq.mita`. The CLI embeds these sources and loads them at startup;
building with the Cargo feature `nyaodumo` omits the embedded standard library.
The explicit `odomu.mita` loader remains available in source checkouts.

Core list/function helpers include `lawakucha`, `lawakuchakucha`,
`kuchakucha`, `tiga`, `tigamani`, `si`, `valo`, `mosi`, `tomo`, `domu`,
`mito`, `odomu`, `untasi`, `eleka`, `kuzitomo`, `todo`, `biat`, `ika`,
`tigakundala`, `mitosi`, `elekasi`, `manisi`, `sadasi`, `kuchasi`, `tomosi`,
`tomotomo`, `lawatomo`, `kundalasi`, `movosi`, `tigatomo`, `tigakucha`,
`kasi`, `nyekasi`, `inusi`, and `indu`.

`odomu/macros.mita` also defines the macros `kasi`, `nyekasi`, `kuzitomo`
(short-circuit and), `todo` (short-circuit or), `platamuhe`, and
`tigadomu` (list iteration). Restart macros `untamovodala` and `untamovo`,
the arity-dispatch macro `muhedala`, and the named block `untazido` are also
defined there. In the VM, the macro definitions of `kasi` and
`nyekasi` take precedence in call position over the compatibility functions
of the same name.

Sequence helpers in `odomu/seq.mita`:

| Function | Meaning |
|---|---|
| `sitomo` | map over one or more lists |
| `mosiunta` | right fold |
| `tigatakekasi` | take while predicate holds |
| `tigadropkasi` | drop while predicate holds |
| `tigadu` | zip two lists |
| `manitiga` | half-open numeric range with step |
| `tigamaplawa` | map and keep non-nil results |
| `sadaberusi` | string map |
| `sadaberudomu` | string for-each |

Sorting and hash conversion helpers: `tigadada`, `tigadada-sort`,
`tigadada-merge`, `tigatake`, `tigadrop`, `mitotigatiga`, `tigamito`.

### 12.3 Networking and HTTP

`odomu/net.mita`:

- `net_listen`, `net_accept`, `net_connect`, `net_read`, `net_write`,
  `net_close`.

`odomu/http.mita`:

- `http_ok`, `http_ok_type`, `http_status`, `http_not_found`, `url_decode`,
  `access_log`, `handle_connection`, `serve_loop`, `run_server`.

`odomu/http_nonblock.mita`:

- `handle_connection_timeout`, `serve_loop_nonblock`, `run_server_nonblock`.
  These use `sys_set_nonblocking`, `sys_wait_readable`, and
  `sys_read_http_timeout`.

`odomu/http_tls.mita`:

- `run_server_tls` for PEM certificate/key HTTPS.
- Linux VM links OpenSSL; native runtime loads OpenSSL with `dlopen`.
- Non-Linux platforms return a clean `platform` error for TLS.

`odomu/sys.mita` provides process helpers (`getpid`, `getppid`, `getuid`,
`geteuid`, `getgid`, `getegid`, `kill`, `raise_signal`).
`odomu/signal.mita` provides `sigaction`. `odomu/test.mita` provides the
`mitodada` assertion and `dadasada` runner. These modules are loaded
explicitly; they are not part of the embedded base library.

### 12.4 HTTP request shape

`sys_http_parse_request` returns:

```lisp
(method path query version headers body)
```

`headers` is a list of two-element `(name value)` lists in request order.
HTTP responses are strings with a status line, headers, a blank line, and a
body.

### 12.5 Garbage collection

The VM uses a non-moving collector. The public controls are:

- `(pupu)` — collect and return the number of reclaimed nodes.
- `(pupumani)` — number of live tracked nodes.
- `(pupumovo)` — begin incremental marking.
- `(pupueleka n)` — perform up to `n` marking steps.
- `(pupusada)` — finish/join and sweep.
- `(pupukuzi [threads])` — stop-the-world parallel marking.
- `(pupudomu)` — start a barrier-driven background marker.

GC does not move objects; FFI pointers and sockets remain valid. Native uses a
conservative mark-sweep collector; `pupu`/`pupumani` work there as explicit
collection/live count.

### 12.6 FFI, processes, and TLS

- `(mite "lib.so" "symbol" arg ...)` calls C with 0–2 int/string arguments or
  3–4 integer arguments and returns an integer. `mite_str` returns a string or
  nil.
- `(sys_spawn (muhe () ...))` forks the VM and runs the closure in a child;
  `(sys_waitpid pid)` returns the exit code or `128 + signal`. Unix only.
- `(sys_tls_listen port host cert.pem key.pem)` returns a TLS listener fd;
  `sys_accept`, `sys_read_http`, `sys_write`, `sys_close`, and `sys_peer_addr`
  work transparently with TLS sockets.

## 13. Errors and diagnostics

- Parse errors include `line:col`.
- Undefined globals, wrong types, arity errors, division by zero, overflow,
  bad indices, IO failures, FFI failures, regex errors, JSON errors, TLS
  failures, and sandbox violations raise runtime errors.
- Runtime errors and uncaught raises include a `stack:` section with MITA
  function names and call-site `line:col`.
- The debugger shows pause and backtrace locations as `file:line:col`,
  including functions loaded through `movoin`.
- `--sandbox` disables FFI (`mite`, `mite_str`), `sys_system`, all filesystem
  operations, environment mutation (`sys_setenv`, `sys_unsetenv`), socket
  creation/accept/connect and TLS listening, non-blocking socket helpers,
  `sys_spawn`/`sys_waitpid`, and `sys_kill`. Disabled calls raise a clean
  `sandbox` error. `sys_getenv` and read-only process queries remain enabled.

## 14. Native backend subset

`mita sada` compiles MITA to a Linux ELF through MLIR/LLVM.

Supported values are signed 64-bit integers, floats, chars, booleans, nil,
strings, symbols, conses, vectors, bytevectors, hash tables, structs, ports,
and closures. Rationals, complex numbers, and bignums are not available.

Supported syntax:

- `plata` over integers, strings, symbols, booleans, nil, and conses;
- `ka`, `dala`, `zido`, `in`, `movo`, `muhe`, `muhemovo`, `sada`, `sama`,
  `domusi`, `dalasi`, `platasi`, `plataunta`, `upano`;
- float and char literals and numeric promotion are supported;
- top-level macros are expanded before code generation.

Native restrictions:

- `ka` requires exactly three arguments (there is no default else).
- `zido` supports only simple `(var init)` bindings, not named let or
  destructuring patterns. It evaluates only the first body form.
- `movo` updates an existing local; top-level/global assignment is not
  supported.
- `muhe` and `sada` lambdas take one body form (use `in`) and support fixed
  parameters, a dotted rest parameter, or a single atom rest formal.
  `&kucha`, `&tiga`, and `&sama` formals are rejected.
- `dala` does not recognize `else`; use a final `da` test or a final bare
  expression as the default. A selected test clause evaluates only its first
  body form. This is a known native limitation; `else` works in the VM.
- `dalasi` supports `else` and bare defaults; it evaluates only the first body
  form of a selected clause.
- `sada` is recognized only at top level; internal `sada` blocks are not
  supported.
- `tigadala` is rejected at build time.
- `tigasada`, `movoin`, `valomovo`, `zidodomu`, and nested `samasada` are not
  supported.

Supported builtins:

| Category | Names |
|---|---|
| arithmetic | `celi`, `lata`, `kuzi`, `gusha`, `shato`, `nyeshato`, `aba`, `unta`, `abashato`, `untashato` |
| lists | `lawa`, `kucha`, `upa`, `upasi`, `unusi`, `nyasi` |
| strings | `substring`, `string_length`, `string=?`, `string->symbol`, `symbol->string`, `number->string`, `display`, `write`, `sys_string_find`, `sys_string_concat`, `sys_string_ends_with` |
| vectors | `vector`, `make-vector`, `vector?`, `vector-length`, `vector-ref`, `vector-set!`, `vector->list`, `list->vector` |
| bytevectors | `bytes`, `make-bytes`, `bytes?`, `bytes-length`, `bytes-ref`, `bytes-set!`, `bytes->list`, `list->bytes` |
| hash tables | `mitotiga`, `mitotigasi`, `mitotigamovo`, `mitotigamito`, `mitotigamitosi`, `mitotigaika`, `mitotigamani`, `mitotigalawa`, `mitotigakucha` |
| structs | `make-struct`, `struct?`, `struct-name`, `struct-length`, `struct-ref`, `struct-set!` |
| ports | `open-output-string`, `open-input-string`, `open-input-file`, `open-output-file`, `port?`, `write-to`, `display-to`, `write-string`, `get-output-string`, `read-line`, `read-char`, `close-port` |
| output | `beru`, `sys_log` |
| FFI | `mite`, `mite_str` |
| sockets | `sys_listen`, `sys_accept`, `sys_connect`, `sys_read`, `sys_write`, `sys_close`, `sys_peer_addr`, `sys_tls_listen` |
| HTTP | `sys_read_http`, `sys_http_parse_request`, `sys_http_response`, `sys_url_decode`, `sys_http_body_length`, `sys_time_clf`, `sys_access_log` |
| files | `sys_read_file`, `sys_file_exists` |
| process | `syscall`, `sys_getpid`, `sys_getppid`, `sys_getuid`, `sys_geteuid`, `sys_getgid`, `sys_getegid`, `sys_kill`, `sys_raise`, `sys_exit`, `sys_sigaction`, `sys_args` |
| GC | `pupu`, `pupumani` |

Not supported natively: non-blocking HTTP helpers (`sys_set_nonblocking`,
`sys_wait_readable`, `sys_read_http_timeout`), `sys_spawn`/`sys_waitpid`,
environment and time helpers, JSON, regex, multiple values,
`string_ref`, `string->list`, `list->string`, `string-append`, and character
operations.

An unbound identifier used as a value evaluates to a symbol; an unbound name
in function position is a build error. Unsupported forms generally fail at
build time with a clear error; a few checks happen at run time.

Native builds target Linux ELF; `x86_64`, `aarch64`, and `riscv64` triples are
supported. `--target` also accepts the ESP32 family (`esp32`, `esp32s2`,
`esp32s3`, `esp32c2`, `esp32c3`, `esp32c5`, `esp32c6`, `esp32c61`, `esp32h2`,
`esp32h4`, `esp32h21`, `esp32p4`) with `--emit-object`; these emit relocatable
objects for an ESP-IDF link and do not include the POSIX runtime. The native runtime loads OpenSSL dynamically, so TLS builds need no
extra link flags.

## 15. Execution environments and CLI

The CLI is not part of the language semantics but is the reference execution
environment.

```text
mita [options] [file ...] [-- script-args ...]
mita domu [options] [file ...] [-- script-args ...]
mita sada [build options] files... -o output
mita dada [--check] [-w] [file ...]
mita tiga zido [dir]
mita tiga tomo [dir]
mita tiga mitosi <query> [dir]
mita tiga valomovo [dir]
mita tiga domu [dir]
mita lsp
```

- `domu` runs files/expressions; the default invocation runs the same way.
- A default build loads the embedded `odomu` library before user actions. A
  build with the Cargo feature `nyaodumo` has no embedded standard library.
- A directory argument reads every immediate `*.mita` file, resolves the
  `movoin` edges among those files, and loads dependencies before dependents.
  Independent files remain lexicographically sorted. Circular imports are
  rejected before any file executes. Subdirectories are not scanned. All files
  share one VM and macro environment, and execution stops at the first error.
- `sada` builds a native Linux ELF.
- `dada` formats source.
- `tiga` manages packages; `zido` creates, `tomo` installs, `movo` updates,
  `tigasi` lists, `mitosi` searches the registry, `valomovo` publishes to a
  local registry, and `domu` runs.
- `lsp` is the Language Server Protocol server. It supports document sync,
  diagnostics, completion, hover, go-to-definition, references, and rename.
  Navigation spans open documents and `.mita` files under the initialize
  `rootUri`.
- `-e <expr>` evaluates and prints an expression.
- `-sexpr` selects s-expression printing.
- `-trace`/`--trace`, `-debug`/`--debug`, `-break`/`--break <line>`
  (repeatable), `-dump-bytecode`/`--dump-bytecode`, `-profile`/`--profile`,
  and `-sandbox`/`--sandbox` control diagnostics and execution.
- `-doprompt <0|1>` and `-prompt <text>` control the REPL prompt.
- With no files or `-e`, the CLI enters the REPL. The REPL buffers complete
  forms, supports `!!`/`!n` history and `?prefix` completion, and reports
  unmatched parentheses with `line:col`.

`sys_args` returns script arguments after `--` in the VM and the native
executable's arguments after the program name.

## Appendix A. Grammar summary

```ebnf
program        = { datum } ;
datum          = list | atom | quoted ;
list           = "(" [ datum { datum } [ "." datum ] ] ")" ;
quoted         = "'" datum | "`" datum | "," datum | ",@" datum ;
atom           = symbol | integer | float | string | character ;
symbol         = symbol-initial { symbol-char } ;
symbol-initial = letter | "_" | "&" | "-" | "?" | "!" | "*" | "/" | "<" | ">" | "=" | "+" ;
symbol-char    = letter | digit | "_" | "&" | "-" | "?" | "!" | "*" | "/" | "<" | ">" | "=" ;
integer        = [ "+" | "-" ] digit { digit } ;
float          = [ "+" | "-" ] digit { digit } "." digit { digit } ;
string         = '"' { string-char | escape } '"' ;
character      = "#\\" ( named-character | unicode-character | any-character ) ;
comment        = line-comment | block-comment ;
line-comment   = ";" { any-character-except-newline } newline ;
block-comment  = "#|" { block-comment | any-character } "|#" ;
```

Block comments nest. `#\xNN` uses hexadecimal Unicode scalar digits. A leading
`+` or `-` starts a number when followed by a digit; otherwise it starts a
symbol. `+` may appear only as the first character of a symbol. The predefined
constants (`da`, `nye`, `nil`, `nya`, `unu`, `du`, `unudu`, `dudu`, `mani`)
are lexically symbols. The reader does not produce vector, hash-table,
bytevector, or struct literals.

## Appendix B. Reserved forms

```text
plata platashato nyeplata nyeplatatomo
ka dala in zido zidokuzi domusi zidodomu
dalasi tigadala movo muhe muhemovo
sada sama samasada platasi plataunta upano
tigasada movoin valomovo
```

Reserved forms cannot be redefined by `samasada` and are not ordinary
variables.

## Appendix C. Conformance checklist

A VM implementation conforms if it:

- reads the syntax in §2–§3 and produces the values in §4;
- implements `da`-only truthiness and the `shato` rules in §4.2;
- supports lexical cells, closures, `movo`, and the tail-call behavior in
  §5.4;
- implements every special form in §6 and the numeric rules in §10;
- provides the core builtins and `odomu` library surface in §12;
- reports errors as `(error kind "message")` and supports conditions;
- supports modules, imports, macros, and the CLI execution model in §15.

The native backend conforms only to the subset in §14. The tree interpreter
is a compatibility implementation and is not a conformance target.

## Appendix D. VM builtin index

The VM registers the following 213 builtin names. Some entries are
Unix-only or platform-stubbed in this build; the portable core described in
§12 is the conformance surface. Native support is listed separately in §14.

```text
aba abashato abs apply ash beru bigint bignum? bytes bytes->list bytes-length
bytes-ref bytes-set! bytes? ceiling celi char->integer char-alphabetic?
char-downcase char-lower-case? char-numeric? char-upcase char-upper-case?
char-whitespace? char? close-port complex complex? conjugate denominator
display display-to error-kind error-message error? eval evenp expt floor
format function-arity function-doc function-name function? get-output-string
gusha mitotigamani mitotigaika mitotigamitosi mitotigalawa mitotigamito mitotigamovo
mitotigakucha mitotigasi imag-part integer->char json-parse json-stringify kucha kuzi
kw-ref lata lawa list->bytes list->string list->vector logand logior lognot
logxor make-bytes mitotiga make-struct make-vector max min minusp mite
mite_str mod number->string numberp numerator nyasi nyeshato oddp
open-input-file open-input-string open-output-file open-output-string plusp
port? pupu pupudomu pupueleka pupukuzi pupumani pupumovo pupusada random ratio
rational? read read-char read-line real-part regex-captures regex-find regex-match?
regex-replace regex-split round shato sqrt string->list string->symbol
string-append string-downcase string-normalize string-upcase string=? string_length string_ref
struct-length struct-name struct-ref struct-set! struct? substring
symbol->string sys_accept sys_access_log sys_append_file sys_args sys_close
sys_connect sys_delete_file sys_exit sys_file_exists sys_file_size sys_getegid
sys_getenv sys_geteuid sys_getgid sys_getpid sys_getppid sys_getuid
sys_http_body_length sys_http_not_found sys_http_ok sys_http_parse_path
sys_http_parse_request sys_http_response sys_is_dir sys_kill sys_list_dir
sys_listen sys_log sys_mkdir sys_peer_addr sys_raise sys_read sys_read_file
sys_read_http sys_read_http_timeout sys_rename_file sys_set_nonblocking
sys_setenv sys_sigaction sys_sleep_ms sys_spawn sys_stdin_read_line
sys_string_concat sys_string_ends_with sys_string_find sys_string_length
sys_string_replace sys_string_split sys_string_substr sys_string_trim
sys_system sys_time_clf sys_tls_listen sys_unix_time sys_unix_time_ms
sys_unsetenv sys_url_decode sys_utc_time sys_wait_readable sys_waitpid
sys_write sys_write_file syscall truncate unta untashato unusi upa upasi
values vector vector->list vector-append vector-copy vector-fill!
vector-for-each vector-length vector-map vector-ref vector-set! vector? write
write-string write-to zerop
```
