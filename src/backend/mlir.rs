//! MLIR LLVM-dialect code generation for MITA.
//!
//! Lowers a list of top-level expressions to a single `module { ... }` of
//! LLVM dialect IR. Every MITA value is `!llvm.struct<(i64, i64)>` (the
//! `mita_value { int64_t tag; int64_t payload; }` C ABI). Scalars are built
//! with `llvm.insertvalue`; heap-backed values (strings/symbols/lists/vectors/bytevectors/hash/struct/ports) are
//! built by calling the C runtime constructors.
//!
//! Scope: integer/float/char/string/quote literals, `celi/lata/kuzi/gusha`,
//! comparisons, `upa/lawa/kucha`, `ka`, `dala`, `zido`, `in`, `movo`,
//! `plata`, `beru`, top-level sequencing, an automatic print of the final
//! top-level result (mirroring the interpreter's `load()`), fixed-arity
//! `sada` functions with two-phase name resolution, non-capturing `muhe`
//! lambdas, and closure creation / dynamic calls through `mita_call`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::expr::Expr;
use crate::token::TokenType;
use crate::type_hint;

const VALUE_TY: &str = "!llvm.struct<(i64, i64)>";

/// Runtime functions the current subset can emit calls to. Kept as a fixed
/// list of declarations so the emitted module always lower cleanly; unused
/// declarations are harmless `declare` entries in the resulting LLVM IR.
const DECLS: &[&str] = &[
    "llvm.func @mita_add(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sub(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_mul(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_div(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_eq(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_ne(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_lt(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_gt(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_le(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_ge(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_cons(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_float(f64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_char(i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_vector(!llvm.ptr, i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_make_vector(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_vector_p(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_vector_length(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_vector_ref(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_vector_set(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_vector_to_list(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_list_to_vector(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_bytes(!llvm.ptr, i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_make_bytes(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_bytes_p(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_bytes_length(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_bytes_ref(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_bytes_set(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_bytes_to_list(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_list_to_bytes(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_make_hash_table() -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_hash_p(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_hash_set(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_hash_ref(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_hash_ref_default(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_hash_has_key(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_hash_delete(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_hash_count(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_hash_keys(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_hash_values(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_make_struct(!llvm.ptr, i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_struct_p(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_struct_name(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_struct_length(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_struct_ref(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_struct_set(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_open_output_string() -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_open_input_string(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_open_input_file(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_open_output_file(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_port_p(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_write_to(!llvm.ptr, i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_display_to(!llvm.ptr, i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_write_string(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_get_output_string(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_read_line(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_read_char(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_close_port(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_car(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_cdr(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_truthy(!llvm.struct<(i64, i64)>) -> i64",
    "llvm.func @mita_print(!llvm.ptr, i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_print_value(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_string(!llvm.ptr, i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_symbol(!llvm.ptr, i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_cell_new(!llvm.struct<(i64, i64)>) -> i64",
    "llvm.func @mita_cell_get(i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_cell_set(i64, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_make_closure(!llvm.ptr, i64, i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_make_closure_env(!llvm.ptr, i64, i64, !llvm.ptr, i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_env_alloc(i64) -> !llvm.ptr",
    "llvm.func @mita_env_set(!llvm.ptr, i64, i64) -> !llvm.ptr",
    "llvm.func @mita_env_cell(!llvm.ptr, i64) -> i64",
    "llvm.func @mita_ffi_int(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.ptr, i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_ffi_str(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.ptr, i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_string_length_chars(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_substring2(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_substring3(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_string_eq(!llvm.ptr, i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_string_to_symbol(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_symbol_to_string(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_number_to_string(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_display(!llvm.ptr, i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_write(!llvm.ptr, i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_listen(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_accept(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_connect(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_read(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_write(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_close(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_peer_addr(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_tls_listen(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_null(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_consp(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_atom(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_string_concat(!llvm.ptr, i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_string_ends_with(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_log(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_url_decode(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_http_body_length(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_time_clf() -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_http_response(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_read_http(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_http_parse_request(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_access_log(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_guard(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_unwind_protect(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_throw(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_gc_collect() -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_gc_count() -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_set_args(i32, !llvm.ptr)",
    "llvm.func @mita_read_file(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_file_exists(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_string_find(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_args() -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_rest_list(!llvm.ptr, i64, i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_call(!llvm.struct<(i64, i64)>, !llvm.ptr, i64) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_panic(!llvm.ptr)",
    "llvm.func @mita_syscall(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_getpid() -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_getppid() -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_getuid() -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_geteuid() -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_getgid() -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_getegid() -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_kill(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_raise(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sys_exit(!llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
    "llvm.func @mita_sigaction(!llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>, !llvm.struct<(i64, i64)>) -> !llvm.struct<(i64, i64)>",
];

/// A parsed function definition pending compilation.
struct FnDef {
    /// MLIR symbol name including the leading `@` (e.g. `@fak`, `@lambda0`).
    name: String,
    params: Vec<String>,
    /// Dotted rest parameter, if any.
    rest: Option<String>,
    body: Rc<Expr>,
    /// Enclosing locals captured by this function, in environment order.
    captures: Vec<String>,
}

/// Module-wide state shared across every emitted function.
struct Shared {
    next: usize,
    block_next: usize,
    globals: Vec<String>,
    seen_strings: HashMap<String, String>,
    /// `sada` function source name (no `@`) -> (fixed arity, variadic), for
    /// direct calls and closure construction.
    known_fns: HashMap<String, (usize, bool)>,
    lambda_count: usize,
    /// Lambdas discovered while compiling a body, awaiting their own body.
    lambda_queue: Vec<FnDef>,
}

/// Per-function compilation state.
struct FnCtx<'a> {
    shared: &'a mut Shared,
    /// Entry-block `llvm.alloca`s, emitted before the instruction stream so
    /// every slot dominates its uses across branches.
    prologue: String,
    /// The instruction stream (entry block then any branch blocks).
    body: String,
    /// Lexical variable scopes, mapping a name to its alloca slot SSA name.
    scopes: Vec<HashMap<String, String>>,
}

/// Builds the `module { ... }` text for the given top-level expressions.
pub fn compile(exprs: &[Rc<Expr>]) -> Result<String, String> {
    let expanded = crate::compiler::Compiler::expand_toplevel(exprs)?;
    let exprs = expanded.as_slice();
    // Phase 1: scan every top-level `sada` and collect function definitions
    // and names, so bodies (and top-level calls) can forward-reference them.
    let (mut worklist, known_fns) = collect_muhe(exprs)?;

    let mut shared = Shared {
        next: 0,
        block_next: 0,
        globals: Vec::new(),
        seen_strings: HashMap::new(),
        known_fns,
        lambda_count: 0,
        lambda_queue: Vec::new(),
    };

    let mut functions: Vec<String> = Vec::new();

    // Compile `main` first: it may discover lambdas, which are queued and then
    // compiled alongside the `sada` bodies below. Function definitions may be
    // emitted in any order; MLIR resolves `llvm.call` symbols module-wide.
    let main = compile_main(&mut shared, exprs)?;

    loop {
        let def = match worklist.pop() {
            Some(d) => Some(d),
            None => shared.lambda_queue.pop(),
        };
        let Some(def) = def else { break };
        emit_function(&mut shared, def, &mut functions)?;
    }

    functions.push(main);

    let mut out = String::new();
    out.push_str("module {\n");
    for decl in DECLS {
        out.push_str("  ");
        out.push_str(decl);
        out.push('\n');
    }
    for global in &shared.globals {
        out.push_str("  ");
        out.push_str(global);
        out.push('\n');
    }
    for func in &functions {
        out.push_str(func);
    }
    out.push_str("}\n");

    Ok(out)
}

/// Scans top-level `sada` forms and returns their parsed definitions plus a
/// source-name -> (arity, variadic) map.
fn collect_muhe(
    exprs: &[Rc<Expr>],
) -> Result<(Vec<FnDef>, HashMap<String, (usize, bool)>), String> {
    let mut fns = Vec::new();
    let mut known = HashMap::new();
    for expr in exprs {
        let Expr::Cons { lawa, kucha } = expr.as_ref() else {
            continue;
        };
        let Some(tok) = lawa.get_atom() else {
            continue;
        };
        if tok.text != "sada" {
            continue;
        }
        let defs = kucha.lawa();
        let mut current = defs;
        while let Expr::Cons { lawa: def, kucha: rest } = current.as_ref() {
            let name_tok = def
                .lawa()
                .get_atom()
                .ok_or_else(|| "sada: expected function name".to_string())?;
            let name = name_tok.text.clone();
            let lambda = def.kucha().lawa();
            let (params, rest_param, body) = parse_lambda(&lambda)?;
            let variadic = rest_param.is_some();
            known.insert(name.clone(), (params.len(), variadic));
            fns.push(FnDef {
                name: mlir_symbol(&name),
                params,
                rest: rest_param,
                body,
                captures: Vec::new(),
            });
            current = rest.clone();
        }
    }
    Ok((fns, known))
}

/// Parses `(muhe (params...) body)` into fixed params, an optional rest name,
/// and the body form.
fn parse_lambda(lambda: &Rc<Expr>) -> Result<(Vec<String>, Option<String>, Rc<Expr>), String> {
    let formals = lambda.kucha().lawa();
    let body = lambda.kucha().kucha().lawa();
    if !lambda.kucha().kucha().kucha().is_nil() {
        return Err("native backend does not support multi-form lambda bodies".to_string());
    }
    let (params, rest) = parse_formals(&formals)?;
    Ok((params, rest, body))
}

/// Extracts fixed params and an optional dotted rest parameter.
fn parse_formals(formals: &Rc<Expr>) -> Result<(Vec<String>, Option<String>), String> {
    match formals.as_ref() {
        Expr::Atom(tok) => Ok((Vec::new(), Some(tok.text.clone()))),
        Expr::Nil => Ok((Vec::new(), None)),
        Expr::Cons { .. } => {
            let mut params = Vec::new();
            let mut f = formals.clone();
            while let Expr::Cons { lawa, kucha } = f.as_ref() {
                let tok = lawa
                    .get_atom()
                    .ok_or_else(|| "lambda: expected parameter name".to_string())?;
                if tok.text.starts_with('&') {
                    return Err(format!(
                        "native backend does not support {} formals",
                        tok.text
                    ));
                }
                params.push(tok.text.clone());
                f = kucha.clone();
            }
            if f.is_nil() {
                Ok((params, None))
            } else {
                let rest = f
                    .get_atom()
                    .ok_or_else(|| "lambda: expected rest parameter".to_string())?;
                Ok((params, Some(rest.text.clone())))
            }
        }
    }
}

fn mlir_symbol(name: &str) -> String {
    let mut out = String::from("@");
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    out
}

/// Compiles the `main` function: runs each top-level expression in order
/// (skipping `sada`), auto-prints the final result, and returns 0.
fn compile_main(shared: &mut Shared, exprs: &[Rc<Expr>]) -> Result<String, String> {
    let mut ctx = FnCtx::new(shared);
    ctx.body.push_str(
        "    llvm.call @mita_set_args(%argc, %argv) : (i32, !llvm.ptr) -> ()\n",
    );

    let mut last: Option<String> = None;
    for expr in exprs {
        if is_muhe(expr) {
            continue;
        }
        last = Some(ctx.gen_expr(expr)?);
    }

    if let Some(result) = last {
        ctx.emit_print_value(&result);
    }

    let zero = ctx.fresh();
    ctx.body
        .push_str(&format!("    {} = llvm.mlir.constant(0 : i32) : i32\n", zero));
    ctx.body
        .push_str(&format!("    llvm.return {} : i32\n", zero));

    let mut s = String::new();
    s.push_str("  llvm.func @main(%argc: i32, %argv: !llvm.ptr) -> i32 {\n");
    s.push_str(&ctx.prologue);
    s.push_str(&ctx.body);
    s.push_str("  }\n");
    Ok(s)
}

fn is_muhe(expr: &Rc<Expr>) -> bool {
    match expr.as_ref() {
        Expr::Cons { lawa, .. } => lawa
            .get_atom()
            .map(|t| t.text == "sada")
            .unwrap_or(false),
        _ => false,
    }
}

/// Compiles one function (a `sada` def or a lambda) into a full `llvm.func`.
fn emit_function(shared: &mut Shared, def: FnDef, out: &mut Vec<String>) -> Result<(), String> {
    let mut ctx = FnCtx::new(shared);

    // Captured names arrive as an array of cell pointers. Keep the pointer in
    // a slot so reads and writes share the same cell with outer closures.
    for (i, name) in def.captures.iter().enumerate() {
        let slot = ctx.alloca_i64();
        ctx.scopes[0].insert(name.clone(), slot.clone());
        let index = ctx.emit_const_i64(i as i64);
        let cell = ctx.fresh();
        ctx.body.push_str(&format!(
            "    {} = llvm.call @mita_env_cell(%env, {}) : (!llvm.ptr, i64) -> i64\n",
            cell, index
        ));
        ctx.emit_store_i64(&slot, &cell);
    }

    // Map each parameter to a boxed cell and load it from the args array.
    for (i, pname) in def.params.iter().enumerate() {
        let gep = ctx.emit_gep("%args", i);
        let val = ctx.emit_load(&gep);
        let cell = ctx.emit_cell_new(&val);
        let slot = ctx.alloca_i64();
        ctx.emit_store_i64(&slot, &cell);
        ctx.scopes[0].insert(pname.clone(), slot);
    }

    if let Some(rest_name) = &def.rest {
        let start = ctx.emit_const_i64(def.params.len() as i64);
        let list = ctx.fresh();
        ctx.body.push_str(&format!(
            "    {} = llvm.call @mita_rest_list(%args, {}, %argc) : (!llvm.ptr, i64, i64) -> {}\n",
            list, start, VALUE_TY
        ));
        let cell = ctx.emit_cell_new(&list);
        let slot = ctx.alloca_i64();
        ctx.emit_store_i64(&slot, &cell);
        ctx.scopes[0].insert(rest_name.clone(), slot);
    }

    let result = ctx.gen_expr(&def.body)?;
    ctx.body
        .push_str(&format!("    llvm.return {} : {}\n", result, VALUE_TY));

    let mut s = String::new();
    s.push_str(&format!(
        "  llvm.func {}(%env: !llvm.ptr, %args: !llvm.ptr, %argc: i64) -> {} {{\n",
        def.name, VALUE_TY
    ));
    s.push_str(&ctx.prologue);
    s.push_str(&ctx.body);
    s.push_str("  }\n");
    out.push(s);
    Ok(())
}

impl<'a> FnCtx<'a> {
    fn new(shared: &'a mut Shared) -> Self {
        FnCtx {
            shared,
            prologue: String::new(),
            body: String::new(),
            scopes: vec![HashMap::new()],
        }
    }

    /// Allocates one i64 slot in the entry block.
    fn alloca_i64(&mut self) -> String {
        let cnt = self.fresh();
        self.prologue.push_str(&format!(
            "    {} = llvm.mlir.constant(1 : i64) : i64\n",
            cnt
        ));
        let slot = self.fresh();
        self.prologue.push_str(&format!(
            "    {} = llvm.alloca {} x i64 {{alignment = 8 : i64}} : (i64) -> !llvm.ptr\n",
            slot, cnt
        ));
        slot
    }

    fn emit_store_i64(&mut self, slot: &str, value: &str) {
        self.body.push_str(&format!(
            "    llvm.store {}, {} : i64, !llvm.ptr\n",
            value, slot
        ));
    }

    fn emit_load_i64(&mut self, slot: &str) -> String {
        let value = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.load {} : !llvm.ptr -> i64\n",
            value, slot
        ));
        value
    }

    fn emit_cell_new(&mut self, value: &str) -> String {
        let cell = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_cell_new({}) : ({}) -> i64\n",
            cell, value, VALUE_TY
        ));
        cell
    }

    fn emit_cell_get(&mut self, cell: &str) -> String {
        let value = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_cell_get({}) : (i64) -> {}\n",
            value, cell, VALUE_TY
        ));
        value
    }

    fn emit_cell_set(&mut self, cell: &str, value: &str) -> String {
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_cell_set({}, {}) : (i64, {}) -> {}\n",
            result, cell, value, VALUE_TY, VALUE_TY
        ));
        result
    }

    fn fresh(&mut self) -> String {
        let name = format!("%{}", self.shared.next);
        self.shared.next += 1;
        name
    }

    fn fresh_block(&mut self) -> String {
        let name = format!("^bb{}", self.shared.block_next);
        self.shared.block_next += 1;
        name
    }

    /// Returns (or creates) the global name holding `content` as a byte array.
    fn intern_string(&mut self, content: &str) -> String {
        if let Some(name) = self.shared.seen_strings.get(content) {
            return name.clone();
        }
        let name = format!("@str{}", self.shared.globals.len());
        // Emit a NUL-terminated array. Length-delimited consumers
        // (`mita_string`/`mita_symbol`) pass an explicit length and ignore the
        // extra byte; C-string consumers (`mita_panic`) rely on the `\00`
        // terminator to avoid an out-of-bounds read.
        let mut escaped = escape_mlir_string(content);
        escaped.push_str("\\00");
        let global = format!(
            "llvm.mlir.global internal constant {}(\"{}\") {{addr_space = 0 : i32}} : !llvm.array<{} x i8>",
            name,
            escaped,
            content.len() + 1
        );
        self.shared.globals.push(global);
        self.shared
            .seen_strings
            .insert(content.to_string(), name.clone());
        name
    }

    /// Allocates a single value slot in the entry block, returning its pointer.
    fn alloca_value(&mut self) -> String {
        self.alloca_array(1)
    }

    /// Allocates an array of `n` value slots in the entry block.
    fn alloca_array(&mut self, n: usize) -> String {
        let cnt = self.fresh();
        self.prologue.push_str(&format!(
            "    {} = llvm.mlir.constant({} : i64) : i64\n",
            cnt, n
        ));
        let slot = self.fresh();
        self.prologue.push_str(&format!(
            "    {} = llvm.alloca {} x {} {{alignment = 8 : i64}} : (i64) -> !llvm.ptr\n",
            slot, cnt, VALUE_TY
        ));
        slot
    }

    /// Emits an `i64` constant, returning its SSA name.
    fn emit_const_i64(&mut self, v: i64) -> String {
        let name = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.mlir.constant({} : i64) : i64\n",
            name, v
        ));
        name
    }

    fn emit_null_ptr(&mut self) -> String {
        let zero = self.emit_const_i64(0);
        let ptr = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.inttoptr {} : i64 to !llvm.ptr\n",
            ptr, zero
        ));
        ptr
    }

    /// Emits `llvm.store` of `value` into slot `slot`.
    fn emit_store(&mut self, slot: &str, value: &str) {
        self.body.push_str(&format!(
            "    llvm.store {}, {} : {}, !llvm.ptr\n",
            value, slot, VALUE_TY
        ));
    }

    /// Emits `llvm.load` of slot `slot`, returning the loaded value name.
    fn emit_load(&mut self, slot: &str) -> String {
        let value = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.load {} : !llvm.ptr -> {}\n",
            value, slot, VALUE_TY
        ));
        value
    }

    /// Emits a `getelementptr` to element `idx` of the array at `base`.
    fn emit_gep(&mut self, base: &str, idx: usize) -> String {
        let i = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.mlir.constant({} : i64) : i64\n",
            i, idx
        ));
        let ptr = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.getelementptr {}[{}] : (!llvm.ptr, i64) -> !llvm.ptr, {}\n",
            ptr, base, i, VALUE_TY
        ));
        ptr
    }

    fn emit_print_value(&mut self, value: &str) {
        let printed = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_print_value({}) : ({}) -> {}\n",
            printed, value, VALUE_TY, VALUE_TY
        ));
    }

    /// Emits a call to a binary runtime function.
    fn emit_binary(&mut self, fname: &str, a: &str, b: &str) -> String {
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @{}({}, {}) : ({}, {}) -> {}\n",
            result, fname, a, b, VALUE_TY, VALUE_TY, VALUE_TY
        ));
        result
    }

    /// Emits a call to a unary runtime function.
    fn emit_unary(&mut self, fname: &str, a: &str) -> String {
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @{}({}) : ({}) -> {}\n",
            result, fname, a, VALUE_TY, VALUE_TY
        ));
        result
    }

    /// Creates a closure value wrapping the function `name` of `arity` args.
    fn emit_closure(&mut self, name: &str, arity: usize, variadic: bool) -> String {
        let ptr = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.mlir.addressof {} : !llvm.ptr\n",
            ptr, name
        ));
        let arity_val = self.emit_const_i64(arity as i64);
        let variadic_val = self.emit_const_i64(if variadic { 1 } else { 0 });
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_make_closure({}, {}, {}) : (!llvm.ptr, i64, i64) -> {}\n",
            result, ptr, arity_val, variadic_val, VALUE_TY
        ));
        result
    }

    /// Integer literal: `{ tag = 2, payload = v }` built with insertvalue.
    fn emit_int(&mut self, v: i64) -> String {
        self.emit_tagged(2, v)
    }

    /// Boolean literal: `{ tag = 1, payload = v ? 1 : 0 }`.
    fn emit_bool(&mut self, v: bool) -> String {
        self.emit_tagged(1, if v { 1 } else { 0 })
    }

    fn emit_float(&mut self, v: f64) -> String {
        let number = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.mlir.constant({:?} : f64) : f64\n",
            number, v
        ));
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_float({}) : (f64) -> {}\n",
            result, number, VALUE_TY
        ));
        result
    }

    fn emit_char(&mut self, ch: char) -> String {
        let code = self.emit_const_i64(ch as u32 as i64);
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_char({}) : (i64) -> {}\n",
            result, code, VALUE_TY
        ));
        result
    }

    /// nil / nya: `{ tag = 0, payload = 0 }`.
    fn emit_nil(&mut self) -> String {
        self.emit_tagged(0, 0)
    }

    /// Builds a `{ tag, payload }` value with `llvm.insertvalue`.
    fn emit_tagged(&mut self, tag: i64, payload: i64) -> String {
        let undef = self.fresh();
        self.body
            .push_str(&format!("    {} = llvm.mlir.undef : {}\n", undef, VALUE_TY));
        let tagv = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.mlir.constant({} : i64) : i64\n",
            tagv, tag
        ));
        let with_tag = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.insertvalue {}, {}[0] : {}\n",
            with_tag, tagv, undef, VALUE_TY
        ));
        let payloadv = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.mlir.constant({} : i64) : i64\n",
            payloadv, payload
        ));
        let value = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.insertvalue {}, {}[1] : {}\n",
            value, payloadv, with_tag, VALUE_TY
        ));
        value
    }

    /// String literal via `mita_string(ptr, len)`.
    fn emit_string(&mut self, content: &str) -> String {
        let global = self.intern_string(content);
        let ptr = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.mlir.addressof {} : !llvm.ptr\n",
            ptr, global
        ));
        let len = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.mlir.constant({} : i64) : i64\n",
            len,
            content.len()
        ));
        let value = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_string({}, {}) : (!llvm.ptr, i64) -> {}\n",
            value, ptr, len, VALUE_TY
        ));
        value
    }

    /// Symbol literal via `mita_symbol(ptr, len)`.
    fn emit_symbol(&mut self, content: &str) -> String {
        let global = self.intern_string(content);
        let ptr = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.mlir.addressof {} : !llvm.ptr\n",
            ptr, global
        ));
        let len = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.mlir.constant({} : i64) : i64\n",
            len,
            content.len()
        ));
        let value = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_symbol({}, {}) : (!llvm.ptr, i64) -> {}\n",
            value, ptr, len, VALUE_TY
        ));
        value
    }

    /// Looks up a variable's slot in the innermost scope containing it.
    fn lookup_var(&self, name: &str) -> Option<String> {
        for scope in self.scopes.iter().rev() {
            if let Some(slot) = scope.get(name) {
                return Some(slot.clone());
            }
        }
        None
    }

    /// Compiles a constant/symbol atom (used for literals and quote).
    fn constant_value(&mut self, text: &str) -> String {
        match text {
            "nil" | "nya" => self.emit_nil(),
            "da" => self.emit_bool(true),
            "nye" => self.emit_bool(false),
            "unu" => self.emit_int(1),
            "du" => self.emit_int(2),
            "unudu" => self.emit_int(3),
            "dudu" => self.emit_int(4),
            "mani" => self.emit_int(5),
            other => self.emit_symbol(other),
        }
    }

    fn gen_expr(&mut self, expr: &Expr) -> Result<String, String> {
        match expr {
            Expr::Cons { .. } => self.gen_call(expr),
            Expr::Nil => Ok(self.emit_nil()),
            Expr::Atom(tok) => match tok.typ {
                TokenType::Number => Ok(self.emit_int(tok.num)),
                TokenType::Float => Ok(self.emit_float(tok.float)),
                TokenType::Char => Ok(self.emit_char(tok.ch)),
                TokenType::String => Ok(self.emit_string(&tok.text)),
                _ => match tok.text.as_str() {
                    "nil" | "nya" | "da" | "nye" | "unu" | "du" | "unudu" | "dudu"
                    | "mani" => Ok(self.constant_value(&tok.text)),
                    // Name resolution: local slot -> known muhe -> capture
                    // error -> unbound symbol (falsy, matching the VM).
                    _ => {
                        if let Some(slot) = self.lookup_var(&tok.text) {
                            let cell = self.emit_load_i64(&slot);
                            Ok(self.emit_cell_get(&cell))
                        } else if let Some((arity, variadic)) =
                            self.shared.known_fns.get(&tok.text).copied()
                        {
                            Ok(self.emit_closure(&mlir_symbol(&tok.text), arity, variadic))
                        } else {
                            Ok(self.emit_symbol(&tok.text))
                        }
                    }
                },
            },
        }
    }

    fn gen_call(&mut self, expr: &Expr) -> Result<String, String> {
        let head = expr.lawa();
        let args = collect_args(expr.kucha());

        let name = match head.as_ref() {
            Expr::Atom(tok) => tok.text.clone(),
            // A non-atom head is a value (e.g. a lambda): dynamic call.
            _ => return self.gen_dynamic_call(head, &args),
        };

        // Special forms are reserved syntax and cannot be shadowed by locals.
        match name.as_str() {
            "plata" => {
                if args.len() != 1 {
                    return Err("plata expects 1 argument".to_string());
                }
                return self.gen_quote(args[0].clone());
            }
            "ka" => {
                if args.len() != 3 {
                    return Err("ka expects 3 arguments".to_string());
                }
                return self.gen_if(args[0].clone(), args[1].clone(), args[2].clone());
            }
            "dala" => return self.gen_cond(expr.kucha()),
            "zido" => {
                if args.len() < 2 {
                    return Err("zido expects bindings and a body".to_string());
                }
                return self.gen_let(args[0].clone(), args[1].clone());
            }
            "in" => return self.gen_progn(expr.kucha()),
            "movo" => return self.gen_setq(expr.kucha()),
            "sama" => {
                let hint_args = type_hint::proper_list(expr.kucha().as_ref())
                    .ok_or_else(|| "type hint: expected a proper argument list".to_string())?;
                match type_hint::parse_sama(&hint_args) {
                    Ok(type_hint::SamaForm::Hint(inner)) => {
                        return self.gen_expr(inner.as_ref());
                    }
                    Ok(type_hint::SamaForm::Declare) => return Ok(self.emit_nil()),
                    Err(msg) => return Err(format!("type hint: {}", msg)),
                }
            }
            "muhemovo" => {
                if args.is_empty() {
                    return Err("muhemovo expects a target".to_string());
                }
                return self.gen_muhemovo(args[0].clone(), &args[1..]);
            }
            "domusi" => {
                if args.len() != 2 {
                    return Err("domusi expects a test and a body".to_string());
                }
                return self.gen_while(args[0].clone(), args[1].clone());
            }
            "dalasi" => {
                if args.is_empty() {
                    return Err("dalasi expects a key".to_string());
                }
                return self.gen_case(expr.kucha());
            }
            "tigadala" => {
                return Err("tigadala is not supported by the native backend".to_string());
            }
            "platasi" => return self.gen_guard(&args),
            "plataunta" => return self.gen_unwind(&args),
            "upano" => return self.gen_throw(&args),
            "muhe" => {
                if args.len() < 2 {
                    return Err("muhe expects formals and a body".to_string());
                }
                return self.gen_lambda(args[0].clone(), args[1].clone());
            }
            _ => {}
        }

        // Ordinary call heads resolve local slot -> builtin -> known muhe ->
        // error. A local shadowing a builtin or `sada` name wins.
        if self.lookup_var(&name).is_some() {
            return self.gen_dynamic_call(head, &args);
        }
        if let Some(builtin) = builtin_for(&name) {
            return match builtin {
                Builtin::Binary(f) => self.gen_binary(&args, f),
                Builtin::Unary(f) => self.gen_unary(&args, f),
                Builtin::Print => self.gen_output("mita_print", &args),
                Builtin::Ffi(name) => self.gen_ffi(name, &args),
                Builtin::StringEq => self.gen_string_eq(&args),
                Builtin::Substring => self.gen_substring(&args),
                Builtin::Display => self.gen_output("mita_display", &args),
                Builtin::Write => self.gen_output("mita_write", &args),
                Builtin::Listen => self.gen_sys_listen(&args),
                Builtin::StringConcat => self.gen_output("mita_sys_string_concat", &args),
                Builtin::Vector => self.gen_vector(&args),
                Builtin::MakeVector => self.gen_make_vector(&args),
                Builtin::Bytes => self.gen_bytes(&args),
                Builtin::MakeBytes => self.gen_make_bytes(&args),
                Builtin::HashNew => Ok(self.gen_hash_new()),
                Builtin::HashRef => self.gen_hash_ref(&args),
                Builtin::StructNew => self.gen_struct_new(&args),
                Builtin::PortWrite(name) => self.gen_output(name, &args),
                Builtin::Runtime { name, arity } => {
                    self.gen_runtime_call(name, arity, &args)
                }
                Builtin::Syscall => self.gen_syscall(&args),
            };
        }
        if let Some((arity, variadic)) = self.shared.known_fns.get(&name).copied() {
            return self.gen_direct_call(&name, arity, variadic, &args);
        }
        Err(format!("unsupported function: {}", name))
    }

    fn gen_hash_new(&mut self) -> String {
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_make_hash_table() : () -> {}\n",
            result, VALUE_TY
        ));
        result
    }

    fn gen_hash_ref(&mut self, args: &[Rc<Expr>]) -> Result<String, String> {
        if args.len() != 2 && args.len() != 3 {
            return Err("mitotigamito expects 2 or 3 arguments".to_string());
        }
        let table = self.gen_expr(&args[0])?;
        let key = self.gen_expr(&args[1])?;
        let result = self.fresh();
        if args.len() == 2 {
            self.body.push_str(&format!(
                "    {} = llvm.call @mita_hash_ref({}, {}) : ({}, {}) -> {}\n",
                result, table, key, VALUE_TY, VALUE_TY, VALUE_TY
            ));
        } else {
            let fallback = self.gen_expr(&args[2])?;
            self.body.push_str(&format!(
                "    {} = llvm.call @mita_hash_ref_default({}, {}, {}) : ({}, {}, {}) -> {}\n",
                result, table, key, fallback, VALUE_TY, VALUE_TY, VALUE_TY, VALUE_TY
            ));
        }
        Ok(result)
    }

    fn gen_struct_new(&mut self, args: &[Rc<Expr>]) -> Result<String, String> {
        let mut vals = Vec::with_capacity(args.len());
        for arg in args {
            vals.push(self.gen_expr(arg)?);
        }
        let arr = self.alloca_array(vals.len());
        for (i, val) in vals.iter().enumerate() {
            let gep = self.emit_gep(&arr, i);
            self.emit_store(&gep, val);
        }
        let argc = self.emit_const_i64(vals.len() as i64);
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_make_struct({}, {}) : (!llvm.ptr, i64) -> {}\n",
            result, arr, argc, VALUE_TY
        ));
        Ok(result)
    }

    fn gen_bytes(&mut self, args: &[Rc<Expr>]) -> Result<String, String> {
        let mut vals = Vec::with_capacity(args.len());
        for arg in args {
            vals.push(self.gen_expr(arg)?);
        }
        let arr = self.alloca_array(vals.len());
        for (i, val) in vals.iter().enumerate() {
            let gep = self.emit_gep(&arr, i);
            self.emit_store(&gep, val);
        }
        let argc = self.emit_const_i64(vals.len() as i64);
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_bytes({}, {}) : (!llvm.ptr, i64) -> {}\n",
            result, arr, argc, VALUE_TY
        ));
        Ok(result)
    }

    fn gen_make_bytes(&mut self, args: &[Rc<Expr>]) -> Result<String, String> {
        if args.is_empty() || args.len() > 2 {
            return Err("make-bytes expects 1 or 2 arguments".to_string());
        }
        let len = self.gen_expr(&args[0])?;
        let fill = if args.len() == 2 {
            self.gen_expr(&args[1])?
        } else {
            self.emit_int(0)
        };
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_make_bytes({}, {}) : ({}, {}) -> {}\n",
            result, len, fill, VALUE_TY, VALUE_TY, VALUE_TY
        ));
        Ok(result)
    }

    fn gen_vector(&mut self, args: &[Rc<Expr>]) -> Result<String, String> {
        let mut vals = Vec::with_capacity(args.len());
        for arg in args {
            vals.push(self.gen_expr(arg)?);
        }
        let arr = self.alloca_array(vals.len());
        for (i, val) in vals.iter().enumerate() {
            let gep = self.emit_gep(&arr, i);
            self.emit_store(&gep, val);
        }
        let argc = self.emit_const_i64(vals.len() as i64);
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_vector({}, {}) : (!llvm.ptr, i64) -> {}\n",
            result, arr, argc, VALUE_TY
        ));
        Ok(result)
    }

    fn gen_make_vector(&mut self, args: &[Rc<Expr>]) -> Result<String, String> {
        if args.is_empty() || args.len() > 2 {
            return Err("make-vector expects 1 or 2 arguments".to_string());
        }
        let len = self.gen_expr(&args[0])?;
        let fill = if args.len() == 2 {
            self.gen_expr(&args[1])?
        } else {
            self.emit_nil()
        };
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_make_vector({}, {}) : ({}, {}) -> {}\n",
            result, len, fill, VALUE_TY, VALUE_TY, VALUE_TY
        ));
        Ok(result)
    }

    /// A compile-time-known `sada` function: direct `llvm.call @fn(args, argc)`.
    fn gen_direct_call(
        &mut self,
        name: &str,
        arity: usize,
        variadic: bool,
        args: &[Rc<Expr>],
    ) -> Result<String, String> {
        let arity_ok = if variadic {
            args.len() >= arity
        } else {
            args.len() == arity
        };
        if !arity_ok {
            let expected = if variadic {
                format!("at least {}", arity)
            } else {
                format!("{}", arity)
            };
            return Err(format!(
                "{}: expected {} arguments, got {}",
                name,
                expected,
                args.len()
            ));
        }
        let mut vals = Vec::with_capacity(args.len());
        for arg in args {
            vals.push(self.gen_expr(arg)?);
        }
        let arr = self.alloca_array(vals.len());
        for (i, val) in vals.iter().enumerate() {
            let gep = self.emit_gep(&arr, i);
            self.emit_store(&gep, val);
        }
        let argc = self.emit_const_i64(vals.len() as i64);
        let env = self.emit_null_ptr();
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call {}({}, {}, {}) : (!llvm.ptr, !llvm.ptr, i64) -> {}\n",
            result,
            mlir_symbol(name),
            env,
            arr,
            argc,
            VALUE_TY
        ));
        Ok(result)
    }

    /// `(muhemovo f arg ...)`: target first, then arguments, via `mita_call`.
    fn gen_muhemovo(&mut self, target: Rc<Expr>, args: &[Rc<Expr>]) -> Result<String, String> {
        let fn_val = self.gen_expr(&target)?;

        let mut vals = Vec::with_capacity(args.len());
        for arg in args {
            vals.push(self.gen_expr(arg)?);
        }

        let arr = self.alloca_array(vals.len());
        for (i, val) in vals.iter().enumerate() {
            let gep = self.emit_gep(&arr, i);
            self.emit_store(&gep, val);
        }
        let argc = self.emit_const_i64(vals.len() as i64);
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_call({}, {}, {}) : ({}, !llvm.ptr, i64) -> {}\n",
            result, fn_val, arr, argc, VALUE_TY, VALUE_TY
        ));
        Ok(result)
    }

    /// A runtime closure value (local var or expression): `mita_call(fn, args)`.
    fn gen_dynamic_call(&mut self, head: Rc<Expr>, args: &[Rc<Expr>]) -> Result<String, String> {
        // Evaluate args first, then the function position (matches the VM
        // compiler's ordering).
        let mut vals = Vec::with_capacity(args.len());
        for arg in args {
            vals.push(self.gen_expr(arg)?);
        }
        let fn_val = self.gen_expr(head.as_ref())?;

        let arr = self.alloca_array(vals.len());
        for (i, val) in vals.iter().enumerate() {
            let gep = self.emit_gep(&arr, i);
            self.emit_store(&gep, val);
        }
        let argc = self.emit_const_i64(vals.len() as i64);
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_call({}, {}, {}) : ({}, !llvm.ptr, i64) -> {}\n",
            result, fn_val, arr, argc, VALUE_TY, VALUE_TY
        ));
        Ok(result)
    }

    /// `sada` lambda: queue its body as a function and build a closure value.
    fn gen_lambda(&mut self, formals: Rc<Expr>, body: Rc<Expr>) -> Result<String, String> {
        let (params, rest) = parse_formals(&formals)?;
        let arity = params.len();
        let variadic = rest.is_some();

        let captures = self.capture_names(&body, &params, rest.as_ref());

        let name = format!("@lambda{}", self.shared.lambda_count);
        self.shared.lambda_count += 1;
        self.shared.lambda_queue.push(FnDef {
            name: name.clone(),
            params,
            rest,
            body,
            captures: captures.clone(),
        });

        self.emit_closure_env(&name, arity, variadic, &captures)
    }

    fn capture_names(
        &self,
        body: &Rc<Expr>,
        params: &[String],
        rest: Option<&String>,
    ) -> Vec<String> {
        let mut bound: HashSet<String> = params.iter().cloned().collect();
        if let Some(rest) = rest {
            bound.insert(rest.clone());
        }
        let mut found = Vec::new();
        let mut seen = HashSet::new();
        collect_captures(self, body.as_ref(), &mut bound, &mut found, &mut seen);
        found
    }

    fn emit_closure_env(
        &mut self,
        name: &str,
        arity: usize,
        variadic: bool,
        captures: &[String],
    ) -> Result<String, String> {
        if captures.is_empty() {
            return Ok(self.emit_closure(name, arity, variadic));
        }
        let len = self.emit_const_i64(captures.len() as i64);
        let env = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_env_alloc({}) : (i64) -> !llvm.ptr\n",
            env, len
        ));
        for (i, capture) in captures.iter().enumerate() {
            let slot = self.lookup_var(capture).ok_or_else(|| {
                format!("native backend lost captured variable: {}", capture)
            })?;
            let cell = self.emit_load_i64(&slot);
            let index = self.emit_const_i64(i as i64);
            let stored = self.fresh();
            self.body.push_str(&format!(
                "    {} = llvm.call @mita_env_set({}, {}, {}) : (!llvm.ptr, i64, i64) -> !llvm.ptr\n",
                stored, env, index, cell
            ));
        }
        let ptr = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.mlir.addressof {} : !llvm.ptr\n",
            ptr, name
        ));
        let arity_val = self.emit_const_i64(arity as i64);
        let variadic_val = self.emit_const_i64(if variadic { 1 } else { 0 });
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_make_closure_env({}, {}, {}, {}, {}) : (!llvm.ptr, i64, i64, !llvm.ptr, i64) -> {}\n",
            result, ptr, arity_val, variadic_val, env, len, VALUE_TY
        ));
        Ok(result)
    }

    fn gen_ffi(&mut self, fname: &str, args: &[Rc<Expr>]) -> Result<String, String> {
        if args.len() < 2 || args.len() > 4 {
            return Err(format!(
                "{} expects a library, function name, and 0-2 C arguments",
                if fname == "mita_ffi_str" { "mite_str" } else { "mite" }
            ));
        }
        let lib = self.gen_expr(&args[0])?;
        let name = self.gen_expr(&args[1])?;
        let mut values = Vec::new();
        for arg in &args[2..] {
            values.push(self.gen_expr(arg)?);
        }
        let arr = self.alloca_array(values.len());
        for (index, value) in values.iter().enumerate() {
            let gep = self.emit_gep(&arr, index);
            self.emit_store(&gep, value);
        }
        let argc = self.emit_const_i64(values.len() as i64);
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @{}({}, {}, {}, {}) : ({}, {}, !llvm.ptr, i64) -> {}\n",
            result, fname, lib, name, arr, argc, VALUE_TY, VALUE_TY, VALUE_TY
        ));
        Ok(result)
    }

    fn gen_binary(&mut self, args: &[Rc<Expr>], fname: &str) -> Result<String, String> {
        if args.len() != 2 {
            return Err(format!("{} expects 2 arguments", fname));
        }
        let a = self.gen_expr(&args[0])?;
        let b = self.gen_expr(&args[1])?;
        Ok(self.emit_binary(fname, &a, &b))
    }

    fn gen_unary(&mut self, args: &[Rc<Expr>], fname: &str) -> Result<String, String> {
        if args.len() != 1 {
            return Err(format!("{} expects 1 argument", fname));
        }
        let a = self.gen_expr(&args[0])?;
        Ok(self.emit_unary(fname, &a))
    }

    /// `beru`/`display`/`write`: evaluate all args, store them into an
    /// entry-block array, and call a variadic runtime printer.
    fn gen_output(&mut self, name: &str, args: &[Rc<Expr>]) -> Result<String, String> {
        let mut vals = Vec::with_capacity(args.len());
        for arg in args {
            vals.push(self.gen_expr(arg)?);
        }
        let arr = self.alloca_array(vals.len());
        for (i, val) in vals.iter().enumerate() {
            let gep = self.emit_gep(&arr, i);
            self.emit_store(&gep, val);
        }
        let argc = self.emit_const_i64(vals.len() as i64);
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @{}({}, {}) : (!llvm.ptr, i64) -> {}\n",
            result, name, arr, argc, VALUE_TY
        ));
        Ok(result)
    }

    fn gen_string_eq(&mut self, args: &[Rc<Expr>]) -> Result<String, String> {
        if args.len() < 2 {
            return Err("string=?: expected at least 2 arguments".to_string());
        }
        let mut vals = Vec::with_capacity(args.len());
        for arg in args {
            vals.push(self.gen_expr(arg)?);
        }
        let arr = self.alloca_array(vals.len());
        for (i, val) in vals.iter().enumerate() {
            let gep = self.emit_gep(&arr, i);
            self.emit_store(&gep, val);
        }
        let argc = self.emit_const_i64(vals.len() as i64);
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_string_eq({}, {}) : (!llvm.ptr, i64) -> {}\n",
            result, arr, argc, VALUE_TY
        ));
        Ok(result)
    }

    fn gen_guard(&mut self, args: &[Rc<Expr>]) -> Result<String, String> {
        if args.len() != 2 {
            return Err("platasi: expected handler and body".to_string());
        }
        let handler = self.gen_expr(&args[0])?;
        let body = self.gen_lambda(Rc::new(Expr::Nil), args[1].clone())?;
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_guard({}, {}) : ({}, {}) -> {}\n",
            result, handler, body, VALUE_TY, VALUE_TY, VALUE_TY
        ));
        Ok(result)
    }

    fn gen_unwind(&mut self, args: &[Rc<Expr>]) -> Result<String, String> {
        if args.len() != 2 {
            return Err("plataunta: expected body and cleanup".to_string());
        }
        let body = self.gen_lambda(Rc::new(Expr::Nil), args[0].clone())?;
        let cleanup = self.gen_lambda(Rc::new(Expr::Nil), args[1].clone())?;
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_unwind_protect({}, {}) : ({}, {}) -> {}\n",
            result, body, cleanup, VALUE_TY, VALUE_TY, VALUE_TY
        ));
        Ok(result)
    }

    fn gen_throw(&mut self, args: &[Rc<Expr>]) -> Result<String, String> {
        if args.len() != 1 {
            return Err("upano: expected exactly one value".to_string());
        }
        let value = self.gen_expr(&args[0])?;
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_throw({}) : ({}) -> {}\n",
            result, value, VALUE_TY, VALUE_TY
        ));
        Ok(result)
    }

    fn gen_sys_listen(&mut self, args: &[Rc<Expr>]) -> Result<String, String> {
        if args.len() != 1 && args.len() != 2 {
            return Err("sys_listen: expected 1 or 2 arguments".to_string());
        }
        let port = self.gen_expr(&args[0])?;
        let host = if args.len() == 2 {
            self.gen_expr(&args[1])?
        } else {
            self.emit_nil()
        };
        let result = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_sys_listen({}, {}) : ({}, {}) -> {}\n",
            result, port, host, VALUE_TY, VALUE_TY, VALUE_TY
        ));
        Ok(result)
    }

    fn gen_substring(&mut self, args: &[Rc<Expr>]) -> Result<String, String> {
        if args.len() != 2 && args.len() != 3 {
            return Err("substring: expected 2 or 3 arguments".to_string());
        }
        let mut vals = Vec::with_capacity(args.len());
        for arg in args {
            vals.push(self.gen_expr(arg)?);
        }
        let result = self.fresh();
        if vals.len() == 2 {
            self.body.push_str(&format!(
                "    {} = llvm.call @mita_substring2({}, {}) : ({}, {}) -> {}\n",
                result, vals[0], vals[1], VALUE_TY, VALUE_TY, VALUE_TY
            ));
        } else {
            self.body.push_str(&format!(
                "    {} = llvm.call @mita_substring3({}, {}, {}) : ({}, {}, {}) -> {}\n",
                result, vals[0], vals[1], vals[2], VALUE_TY, VALUE_TY, VALUE_TY, VALUE_TY
            ));
        }
        Ok(result)
    }

    /// A fixed-arity C runtime builtin: `name(arg0, ..., argN)`.
    fn gen_runtime_call(
        &mut self,
        name: &str,
        arity: usize,
        args: &[Rc<Expr>],
    ) -> Result<String, String> {
        if args.len() != arity {
            return Err(format!(
                "{}: expected {} arguments, got {}",
                name,
                arity,
                args.len()
            ));
        }
        let mut vals = Vec::with_capacity(args.len());
        for arg in args {
            vals.push(self.gen_expr(arg)?);
        }
        let result = self.fresh();
        let param_types = vec![VALUE_TY; arity].join(", ");
        self.body.push_str(&format!(
            "    {} = llvm.call @{}({}) : ({}) -> {}\n",
            result,
            name,
            vals.join(", "),
            param_types,
            VALUE_TY
        ));
        Ok(result)
    }

    /// `syscall`: 1–7 args; pad the C 7-argument ABI with nil.
    fn gen_syscall(&mut self, args: &[Rc<Expr>]) -> Result<String, String> {
        if args.is_empty() || args.len() > 7 {
            return Err(format!(
                "syscall expects 1 to 7 arguments, got {}",
                args.len()
            ));
        }
        let mut vals = Vec::with_capacity(7);
        for arg in args {
            vals.push(self.gen_expr(arg)?);
        }
        while vals.len() < 7 {
            vals.push(self.emit_int(0));
        }
        let result = self.fresh();
        let param_types = vec![VALUE_TY; 7].join(", ");
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_syscall({}) : ({}) -> {}\n",
            result,
            vals.join(", "),
            param_types,
            VALUE_TY
        ));
        Ok(result)
    }

    /// `ka`: `llvm.cond_br` with then/else/end blocks; branch results are
    /// stored into an alloca slot and loaded after the merge.
    fn emit_truthy_cmp(&mut self, value: &str) -> String {
        let truth = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_truthy({}) : ({}) -> i64\n",
            truth, value, VALUE_TY
        ));
        let zero = self.fresh();
        self.body
            .push_str(&format!("    {} = llvm.mlir.constant(0 : i64) : i64\n", zero));
        let cmp = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.icmp \"ne\" {}, {} : i64\n",
            cmp, truth, zero
        ));
        cmp
    }

    fn gen_while(&mut self, test_expr: Rc<Expr>, body_expr: Rc<Expr>) -> Result<String, String> {
        let cond_bb = self.fresh_block();
        let body_bb = self.fresh_block();
        let end_bb = self.fresh_block();
        self.body.push_str(&format!("    llvm.br {}\n", cond_bb));

        self.body.push_str(&format!("  {}:\n", cond_bb));
        let test = self.gen_expr(test_expr.as_ref())?;
        let cmp = self.emit_truthy_cmp(&test);
        self.body.push_str(&format!(
            "    llvm.cond_br {}, {}, {}\n",
            cmp, body_bb, end_bb
        ));

        self.body.push_str(&format!("  {}:\n", body_bb));
        let _ = self.gen_expr(body_expr.as_ref())?;
        self.body.push_str(&format!("    llvm.br {}\n", cond_bb));

        self.body.push_str(&format!("  {}:\n", end_bb));
        Ok(self.emit_nil())
    }

    fn gen_case(&mut self, args: Rc<Expr>) -> Result<String, String> {
        let key = self.gen_expr(args.lawa().as_ref())?;
        let slot = self.alloca_value();
        let end_bb = self.fresh_block();
        let mut current = args.kucha();
        let mut has_fallthrough = false;

        while !current.is_nil() {
            let clause = current.lawa();
            let remaining = current.kucha();
            let head_is_else = clause
                .lawa()
                .get_atom()
                .map(|tok| tok.text == "else")
                .unwrap_or(false);
            let is_bare = clause.is_atom()
                || !matches!(clause.lawa().as_ref(), Expr::Cons { .. });
            if head_is_else || is_bare {
                let expr = if head_is_else {
                    clause.kucha().lawa()
                } else {
                    clause.clone()
                };
                let value = self.gen_expr(expr.as_ref())?;
                self.emit_store(&slot, &value);
                self.body.push_str(&format!("    llvm.br {}\n", end_bb));
                has_fallthrough = true;
                break;
            }

            let datums = clause.lawa();
            let body_expr = clause.kucha().lawa();
            let clause_bb = self.fresh_block();
            let next_clause_bb = self.fresh_block();
            let mut datum = datums;
            if datum.is_nil() {
                return Err("dalasi: a clause needs at least one datum".to_string());
            }
            while !datum.is_nil() {
                let literal = self.gen_quote(datum.lawa())?;
                let eq = self.fresh();
                self.body.push_str(&format!(
                    "    {} = llvm.call @mita_eq({}, {}) : ({}, {}) -> {}\n",
                    eq, key, literal, VALUE_TY, VALUE_TY, VALUE_TY
                ));
                let cmp = self.emit_truthy_cmp(&eq);
                let miss_bb = if datum.kucha().is_nil() {
                    next_clause_bb.clone()
                } else {
                    self.fresh_block()
                };
                self.body.push_str(&format!(
                    "    llvm.cond_br {}, {}, {}\n",
                    cmp, clause_bb, miss_bb
                ));
                if datum.kucha().is_nil() {
                    break;
                }
                self.body.push_str(&format!("  {}:\n", miss_bb));
                datum = datum.kucha();
            }

            self.body.push_str(&format!("  {}:\n", clause_bb));
            let value = self.gen_expr(body_expr.as_ref())?;
            self.emit_store(&slot, &value);
            self.body.push_str(&format!("    llvm.br {}\n", end_bb));

            self.body.push_str(&format!("  {}:\n", next_clause_bb));
            if remaining.is_nil() {
                let nil = self.emit_nil();
                self.emit_store(&slot, &nil);
                self.body.push_str(&format!("    llvm.br {}\n", end_bb));
                has_fallthrough = true;
                break;
            }
            current = remaining;
        }

        if !has_fallthrough {
            let nil = self.emit_nil();
            self.emit_store(&slot, &nil);
            self.body.push_str(&format!("    llvm.br {}\n", end_bb));
        }

        self.body.push_str(&format!("  {}:\n", end_bb));
        Ok(self.emit_load(&slot))
    }

    fn gen_if(
        &mut self,
        test_expr: Rc<Expr>,
        then_expr: Rc<Expr>,
        else_expr: Rc<Expr>,
    ) -> Result<String, String> {
        let test_val = self.gen_expr(test_expr.as_ref())?;

        let truth = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_truthy({}) : ({}) -> i64\n",
            truth, test_val, VALUE_TY
        ));
        let zero = self.fresh();
        self.body
            .push_str(&format!("    {} = llvm.mlir.constant(0 : i64) : i64\n", zero));
        let cmp = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.icmp \"ne\" {}, {} : i64\n",
            cmp, truth, zero
        ));

        let slot = self.alloca_value();
        let then_bb = self.fresh_block();
        let else_bb = self.fresh_block();
        let end_bb = self.fresh_block();

        self.body.push_str(&format!(
            "    llvm.cond_br {}, {}, {}\n",
            cmp, then_bb, else_bb
        ));

        self.body.push_str(&format!("  {}:\n", then_bb));
        let then_val = self.gen_expr(then_expr.as_ref())?;
        self.emit_store(&slot, &then_val);
        self.body.push_str(&format!("    llvm.br {}\n", end_bb));

        self.body.push_str(&format!("  {}:\n", else_bb));
        let else_val = self.gen_expr(else_expr.as_ref())?;
        self.emit_store(&slot, &else_val);
        self.body.push_str(&format!("    llvm.br {}\n", end_bb));

        self.body.push_str(&format!("  {}:\n", end_bb));
        Ok(self.emit_load(&slot))
    }

    /// Whether a call head can be compiled by `gen_call` under the resolution
    /// rules (local slot → builtin → known `sada` → special form, or a
    /// non-atom head as a dynamic call). Used by `gen_cond` to decide whether
    /// the last-clause implicit-else fallback is actually compilable: an
    /// uncallable head is a *runtime* error (the fallback may be unreachable),
    /// not a compile error.
    fn head_is_callable(&self, head: &Expr) -> bool {
        match head {
            Expr::Atom(tok) => {
                let name = tok.text.as_str();
                is_special_form(name)
                    || self.lookup_var(name).is_some()
                    || builtin_for(name).is_some()
                    || self.shared.known_fns.contains_key(name)
            }
            // A non-atom head is a value (e.g. a lambda): dynamic call.
            _ => true,
        }
    }

    /// `dala`: a nested `ka` matching the VM/tree semantics exactly.
    fn gen_cond(&mut self, clauses: Rc<Expr>) -> Result<String, String> {
        if clauses.is_nil() {
            return Err("no true case in cond".to_string());
        }
        let clause = clauses.lawa();
        let remaining = clauses.kucha();

        // A bare atom clause evaluates directly.
        if clause.is_atom() {
            return self.gen_expr(clause.as_ref());
        }

        let test_expr = clause.lawa();
        let rest = clause.kucha();

        let test_val = self.gen_expr(test_expr.as_ref())?;

        let truth = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.call @mita_truthy({}) : ({}) -> i64\n",
            truth, test_val, VALUE_TY
        ));
        let zero = self.fresh();
        self.body
            .push_str(&format!("    {} = llvm.mlir.constant(0 : i64) : i64\n", zero));
        let cmp = self.fresh();
        self.body.push_str(&format!(
            "    {} = llvm.icmp \"ne\" {}, {} : i64\n",
            cmp, truth, zero
        ));

        let slot = self.alloca_value();
        let then_bb = self.fresh_block();
        let else_bb = self.fresh_block();
        let end_bb = self.fresh_block();

        self.body.push_str(&format!(
            "    llvm.cond_br {}, {}, {}\n",
            cmp, then_bb, else_bb
        ));

        // Truthy: evaluate the test again if the clause has no body, otherwise
        // the first body expression.
        self.body.push_str(&format!("  {}:\n", then_bb));
        let then_val = if rest.is_nil() {
            self.gen_expr(test_expr.as_ref())?
        } else {
            self.gen_expr(rest.lawa().as_ref())?
        };
        self.emit_store(&slot, &then_val);
        self.body.push_str(&format!("    llvm.br {}\n", end_bb));

        // Falsy: the last clause is an implicit else — re-evaluate the whole
        // clause as an expression — otherwise recurse into the next clause.
        self.body.push_str(&format!("  {}:\n", else_bb));
        if remaining.is_nil() {
            // The implicit-else fallback re-evaluates the whole clause only
            // when its head is callable. An uncallable head (e.g. `(da 'no)`)
            // would be a compile error under `gen_expr`, but the fallback may
            // be unreachable at runtime; mirror the tree interpreter by only
            // failing if this branch is actually taken.
            if self.head_is_callable(clause.lawa().as_ref()) {
                let else_val = self.gen_expr(clause.as_ref())?;
                self.emit_store(&slot, &else_val);
                self.body.push_str(&format!("    llvm.br {}\n", end_bb));
            } else {
                let msg = self.intern_string("cond: implicit else clause is not callable");
                let ptr = self.fresh();
                self.body.push_str(&format!(
                    "    {} = llvm.mlir.addressof {} : !llvm.ptr\n",
                    ptr, msg
                ));
                self.body.push_str(&format!(
                    "    llvm.call @mita_panic({}) : (!llvm.ptr) -> ()\n",
                    ptr
                ));
                self.body.push_str("    llvm.unreachable\n");
            }
        } else {
            let else_val = self.gen_cond(remaining)?;
            self.emit_store(&slot, &else_val);
            self.body.push_str(&format!("    llvm.br {}\n", end_bb));
        }

        self.body.push_str(&format!("  {}:\n", end_bb));
        Ok(self.emit_load(&slot))
    }

    /// `zido`: allocate a slot for each binding, store its value, then
    /// evaluate the body in a fresh scope.
    fn gen_let(&mut self, bindings: Rc<Expr>, body: Rc<Expr>) -> Result<String, String> {
        self.scopes.push(HashMap::new());

        let result = (|| -> Result<String, String> {
            let mut current = bindings;
            while let Expr::Cons { lawa, kucha } = current.as_ref() {
                let var_name = lawa
                    .lawa()
                    .get_atom()
                    .map(|t| t.text.clone())
                    .ok_or_else(|| "zido: expected variable name".to_string())?;
                let val_expr = lawa.kucha().lawa();
                let val = self.gen_expr(val_expr.as_ref())?;
                let cell = self.emit_cell_new(&val);
                let slot = self.alloca_i64();
                self.emit_store_i64(&slot, &cell);
                if let Some(scope) = self.scopes.last_mut() {
                    scope.insert(var_name, slot);
                }
                current = kucha.clone();
            }
            self.gen_expr(body.as_ref())
        })();

        self.scopes.pop();
        result
    }

    /// `in`: evaluate expressions in order; the last value is the result.
    fn gen_progn(&mut self, exprs: Rc<Expr>) -> Result<String, String> {
        let mut result = self.emit_nil();
        let mut current = exprs;
        while let Expr::Cons { lawa, kucha } = current.as_ref() {
            result = self.gen_expr(lawa.as_ref())?;
            current = kucha.clone();
        }
        Ok(result)
    }

    /// `movo`: store to an existing local slot; an unknown variable is a
    /// compile error. Supports multiple var/value pairs.
    fn gen_setq(&mut self, args: Rc<Expr>) -> Result<String, String> {
        let mut current = args;
        let mut result = self.emit_nil();
        while let Expr::Cons { lawa, kucha } = current.as_ref() {
            let var_name = lawa
                .get_atom()
                .map(|t| t.text.clone())
                .ok_or_else(|| "movo: expected variable name".to_string())?;
            let val_expr = match kucha.as_ref() {
                Expr::Cons { lawa, .. } => lawa.clone(),
                _ => return Err("movo: odd number of args".to_string()),
            };
            let val = self.gen_expr(val_expr.as_ref())?;
            let slot = self
                .lookup_var(&var_name)
                .ok_or_else(|| format!("movo: undefined variable {}", var_name))?;
            let cell = self.emit_load_i64(&slot);
            self.emit_cell_set(&cell, &val);
            result = val;
            current = match kucha.as_ref() {
                Expr::Cons { kucha, .. } => kucha.clone(),
                _ => break,
            };
        }
        Ok(result)
    }

    /// `plata` (quote): literals become constants; lists are built recursively
    /// with `mita_cons`.
    fn gen_quote(&mut self, expr: Rc<Expr>) -> Result<String, String> {
        match expr.as_ref() {
            Expr::Nil => Ok(self.emit_nil()),
            Expr::Atom(tok) => match tok.typ {
                TokenType::Number => Ok(self.emit_int(tok.num)),
                TokenType::Float => Ok(self.emit_float(tok.float)),
                TokenType::Char => Ok(self.emit_char(tok.ch)),
                TokenType::String => Ok(self.emit_string(&tok.text)),
                _ => Ok(self.constant_value(&tok.text)),
            },
            Expr::Cons { .. } => {
                let car = self.gen_quote(expr.lawa())?;
                let cdr = self.gen_quote(expr.kucha())?;
                Ok(self.emit_binary("mita_cons", &car, &cdr))
            }
        }
    }
}

/// A builtin function the compiler can emit a direct runtime call for.
enum Builtin {
    Binary(&'static str),
    Vector,
    MakeVector,
    Bytes,
    MakeBytes,
    HashNew,
    HashRef,
    StructNew,
    PortWrite(&'static str),
    Unary(&'static str),
    Print,
    Ffi(&'static str),
    StringEq,
    Substring,
    Display,
    Write,
    Listen,
    StringConcat,
    Runtime { name: &'static str, arity: usize },
    Syscall,
}

/// Whether `name` is a special form (reserved syntax, not shadowable).
fn is_special_form(name: &str) -> bool {
    matches!(
        name,
        "plata"
            | "ka"
            | "dala"
            | "zido"
            | "in"
            | "movo"
            | "muhe"
            | "sama"
            | "muhemovo"
            | "domusi"
            | "dalasi"
            | "tigadala"
            | "platasi"
            | "plataunta"
            | "upano"
    )
}

fn is_predefined_name(name: &str) -> bool {
    matches!(
        name,
        "nil" | "nya" | "da" | "nye" | "unu" | "du" | "unudu" | "dudu" | "mani"
    )
}

/// Collects enclosing locals referenced by a lambda body. The walk is
/// deliberately conservative: names bound by the lambda, by nested lambdas,
/// by `zido`, or by quote are not captured.
fn collect_captures(
    ctx: &FnCtx,
    expr: &Expr,
    bound: &mut HashSet<String>,
    found: &mut Vec<String>,
    seen: &mut HashSet<String>,
) {
    match expr {
        Expr::Nil => {}
        Expr::Atom(tok) => {
            if tok.typ != TokenType::Tiga
                || bound.contains(&tok.text)
                || is_predefined_name(&tok.text)
            {
                return;
            }
            if ctx.lookup_var(&tok.text).is_some() {
                if seen.insert(tok.text.clone()) {
                    found.push(tok.text.clone());
                }
            }
        }
        Expr::Cons { lawa, kucha } => {
            if let Some(head) = lawa.get_atom() {
                match head.text.as_str() {
                    "plata" => return,
                    "muhe" => {
                        let formals = kucha.lawa();
                        let mut inner = bound.clone();
                        if let Ok((params, rest)) = parse_formals(&formals) {
                            inner.extend(params);
                            if let Some(rest) = rest {
                                inner.insert(rest);
                            }
                        }
                        let mut body = kucha.kucha();
                        while let Expr::Cons { lawa, kucha } = body.as_ref() {
                            collect_captures(ctx, lawa.as_ref(), &mut inner, found, seen);
                            body = kucha.clone();
                        }
                        return;
                    }
                    "zido" => {
                        let bindings = kucha.lawa();
                        let body = kucha.kucha().lawa();
                        let mut inner = bound.clone();
                        let mut current = bindings;
                        while let Expr::Cons { lawa: binding, kucha } = current.as_ref() {
                            let var = binding
                                .lawa()
                                .get_atom()
                                .map(|tok| tok.text.clone());
                            collect_captures(
                                ctx,
                                binding.kucha().lawa().as_ref(),
                                &mut inner,
                                found,
                                seen,
                            );
                            if let Some(var) = var {
                                inner.insert(var);
                            }
                            current = kucha.clone();
                        }
                        collect_captures(ctx, body.as_ref(), &mut inner, found, seen);
                        return;
                    }
                    "sada" | "samasada" | "tigasada" | "movoin" | "valomovo" => return,
                    _ => {}
                }
            }
            collect_captures(ctx, lawa.as_ref(), bound, found, seen);
            let mut current = kucha.clone();
            while let Expr::Cons { lawa, kucha } = current.as_ref() {
                collect_captures(ctx, lawa.as_ref(), bound, found, seen);
                current = kucha.clone();
            }
        }
    }
}

/// Maps a builtin call name to its runtime lowering, if it is one.
fn builtin_for(name: &str) -> Option<Builtin> {
    Some(match name {
        "celi" => Builtin::Binary("mita_add"),
        "lata" => Builtin::Binary("mita_sub"),
        "kuzi" => Builtin::Binary("mita_mul"),
        "gusha" => Builtin::Binary("mita_div"),
        "shato" => Builtin::Binary("mita_eq"),
        "nyeshato" => Builtin::Binary("mita_ne"),
        "aba" => Builtin::Binary("mita_lt"),
        "unta" => Builtin::Binary("mita_gt"),
        "abashato" => Builtin::Binary("mita_le"),
        "untashato" => Builtin::Binary("mita_ge"),
        "upa" => Builtin::Binary("mita_cons"),
        "lawa" => Builtin::Unary("mita_car"),
        "kucha" => Builtin::Unary("mita_cdr"),
        "beru" => Builtin::Print,
        "mite" => Builtin::Ffi("mita_ffi_int"),
        "mite_str" => Builtin::Ffi("mita_ffi_str"),
        "vector" => Builtin::Vector,
        "make-vector" => Builtin::MakeVector,
        "bytes" => Builtin::Bytes,
        "make-bytes" => Builtin::MakeBytes,
        "bytes?" => Builtin::Unary("mita_bytes_p"),
        "bytes-length" => Builtin::Unary("mita_bytes_length"),
        "bytes-ref" => Builtin::Binary("mita_bytes_ref"),
        "bytes-set!" => Builtin::Runtime {
            name: "mita_bytes_set",
            arity: 3,
        },
        "bytes->list" => Builtin::Unary("mita_bytes_to_list"),
        "list->bytes" => Builtin::Unary("mita_list_to_bytes"),
        "mitotiga" => Builtin::HashNew,
        "mitotigasi" => Builtin::Unary("mita_hash_p"),
        "mitotigamovo" => Builtin::Runtime {
            name: "mita_hash_set",
            arity: 3,
        },
        "mitotigamito" => Builtin::HashRef,
        "mitotigamitosi" => Builtin::Binary("mita_hash_has_key"),
        "mitotigaika" => Builtin::Binary("mita_hash_delete"),
        "mitotigamani" => Builtin::Unary("mita_hash_count"),
        "mitotigalawa" => Builtin::Unary("mita_hash_keys"),
        "mitotigakucha" => Builtin::Unary("mita_hash_values"),
        "make-struct" => Builtin::StructNew,
        "struct?" => Builtin::Unary("mita_struct_p"),
        "struct-name" => Builtin::Unary("mita_struct_name"),
        "struct-length" => Builtin::Unary("mita_struct_length"),
        "struct-ref" => Builtin::Binary("mita_struct_ref"),
        "struct-set!" => Builtin::Runtime {
            name: "mita_struct_set",
            arity: 3,
        },
        "open-output-string" => Builtin::Runtime {
            name: "mita_open_output_string",
            arity: 0,
        },
        "open-input-string" => Builtin::Unary("mita_open_input_string"),
        "open-input-file" => Builtin::Unary("mita_open_input_file"),
        "open-output-file" => Builtin::Unary("mita_open_output_file"),
        "port?" => Builtin::Unary("mita_port_p"),
        "write-to" => Builtin::PortWrite("mita_write_to"),
        "display-to" => Builtin::PortWrite("mita_display_to"),
        "write-string" => Builtin::Runtime {
            name: "mita_write_string",
            arity: 2,
        },
        "get-output-string" => Builtin::Unary("mita_get_output_string"),
        "read-line" => Builtin::Unary("mita_read_line"),
        "read-char" => Builtin::Unary("mita_read_char"),
        "close-port" => Builtin::Unary("mita_close_port"),
        "vector?" => Builtin::Unary("mita_vector_p"),
        "vector-length" => Builtin::Unary("mita_vector_length"),
        "vector-ref" => Builtin::Binary("mita_vector_ref"),
        "vector-set!" => Builtin::Runtime {
            name: "mita_vector_set",
            arity: 3,
        },
        "vector->list" => Builtin::Unary("mita_vector_to_list"),
        "list->vector" => Builtin::Unary("mita_list_to_vector"),
        "string=?" => Builtin::StringEq,
        "substring" => Builtin::Substring,
        "display" => Builtin::Display,
        "write" => Builtin::Write,
        "string_length" => Builtin::Unary("mita_string_length_chars"),
        "string->symbol" => Builtin::Unary("mita_string_to_symbol"),
        "symbol->string" => Builtin::Unary("mita_symbol_to_string"),
        "number->string" => Builtin::Unary("mita_number_to_string"),
        "sys_listen" => Builtin::Listen,
        "sys_accept" => Builtin::Unary("mita_sys_accept"),
        "sys_connect" => Builtin::Binary("mita_sys_connect"),
        "sys_read" => Builtin::Unary("mita_sys_read"),
        "sys_write" => Builtin::Binary("mita_sys_write"),
        "sys_close" => Builtin::Unary("mita_sys_close"),
        "sys_peer_addr" => Builtin::Unary("mita_sys_peer_addr"),
        "sys_tls_listen" => Builtin::Runtime {
            name: "mita_sys_tls_listen",
            arity: 4,
        },
        "nyasi" => Builtin::Unary("mita_null"),
        "upasi" => Builtin::Unary("mita_consp"),
        "unusi" => Builtin::Unary("mita_atom"),
        "sys_string_concat" => Builtin::StringConcat,
        "sys_string_ends_with" => Builtin::Binary("mita_sys_string_ends_with"),
        "sys_log" => Builtin::Unary("mita_sys_log"),
        "sys_url_decode" => Builtin::Unary("mita_sys_url_decode"),
        "sys_http_body_length" => Builtin::Unary("mita_sys_http_body_length"),
        "sys_time_clf" => Builtin::Runtime {
            name: "mita_sys_time_clf",
            arity: 0,
        },
        "sys_http_response" => Builtin::Runtime {
            name: "mita_sys_http_response",
            arity: 3,
        },
        "sys_read_http" => Builtin::Unary("mita_sys_read_http"),
        "sys_http_parse_request" => Builtin::Unary("mita_sys_http_parse_request"),
        "sys_access_log" => Builtin::Runtime {
            name: "mita_sys_access_log",
            arity: 6,
        },
        "pupu" => Builtin::Runtime {
            name: "mita_gc_collect",
            arity: 0,
        },
        "pupumani" => Builtin::Runtime {
            name: "mita_gc_count",
            arity: 0,
        },
        "sys_args" => Builtin::Runtime {
            name: "mita_sys_args",
            arity: 0,
        },
        "sys_read_file" => Builtin::Unary("mita_read_file"),
        "sys_file_exists" => Builtin::Unary("mita_file_exists"),
        "sys_string_find" => Builtin::Binary("mita_string_find"),
        "sys_getpid" => Builtin::Runtime {
            name: "mita_getpid",
            arity: 0,
        },
        "sys_getppid" => Builtin::Runtime {
            name: "mita_getppid",
            arity: 0,
        },
        "sys_getuid" => Builtin::Runtime {
            name: "mita_getuid",
            arity: 0,
        },
        "sys_geteuid" => Builtin::Runtime {
            name: "mita_geteuid",
            arity: 0,
        },
        "sys_getgid" => Builtin::Runtime {
            name: "mita_getgid",
            arity: 0,
        },
        "sys_getegid" => Builtin::Runtime {
            name: "mita_getegid",
            arity: 0,
        },
        "sys_kill" => Builtin::Runtime {
            name: "mita_kill",
            arity: 2,
        },
        "sys_raise" => Builtin::Runtime {
            name: "mita_raise",
            arity: 1,
        },
        "sys_exit" => Builtin::Runtime {
            name: "mita_sys_exit",
            arity: 1,
        },
        "sys_sigaction" => Builtin::Runtime {
            name: "mita_sigaction",
            arity: 3,
        },
        "syscall" => Builtin::Syscall,
        _ => return None,
    })
}

/// Collects the argument list of a call expression (the `kucha` tail).
fn collect_args(mut list: Rc<Expr>) -> Vec<Rc<Expr>> {
    let mut args = Vec::new();
    while let Expr::Cons { lawa, kucha } = list.as_ref() {
        args.push(lawa.clone());
        list = kucha.clone();
    }
    args
}

/// Escapes a Rust string into an MLIR string literal body (for
/// `llvm.mlir.global`). Backslashes and quotes are escaped; non-printable
/// bytes become `\XX` hex escapes (MLIR's string literal convention).
fn escape_mlir_string(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'\\' => out.push_str("\\\\"),
            b'"' => out.push_str("\\\""),
            0x20..=0x7e => out.push(b as char),
            _ => out.push_str(&format!("\\{:02X}", b)),
        }
    }
    out
}
