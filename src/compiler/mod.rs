use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use crate::eval::Context;
use crate::parser::Parser;
use crate::expr::{tiga_expr, upa, Expr};
use crate::token::{make_tiga, Token, TokenType};
use crate::type_hint;
use crate::vm::value::{Value, Closure, FuncObject, UpvalueDesc};
use crate::vm::isa::*;

#[derive(Clone, Copy)]
enum UpvalueSource {
    Local(u16),
    Upvalue(u16),
}

#[derive(Clone, Copy)]
enum ArgLoc {
    Reg(u8),
    Cell(u16),
}

/// Calls spill already-evaluated arguments to frame cells once register use
/// reaches this point. The remaining registers cover the callee and result.
const SPILL_THRESHOLD: u8 = 56;

struct CaptureEnv {
    bindings: HashMap<String, UpvalueSource>,
}

pub struct MacroEnv {
    defs: HashMap<String, Rc<Expr>>,
    ctx: Context,
    hygiene_counter: u64,
}

impl MacroEnv {
    pub fn new() -> Self {
        MacroEnv {
            defs: HashMap::new(),
            ctx: Context::new(1000),
            hygiene_counter: 1,
        }
    }
}

pub type SharedMacros = Rc<RefCell<MacroEnv>>;

fn head_expr(token: &Rc<Token>) -> Rc<Expr> {
    Rc::new(Expr::Atom(token.clone()))
}

fn renamed_token(token: &Token, name: &str) -> Token {
    Token {
        typ: TokenType::Tiga,
        text: name.to_string(),
        num: 0,
        float: 0.0,
        ch: '\0',
        line: token.line,
        col: token.col,
    }
}

fn fresh_hygiene_name(name: &str, counter: &mut u64) -> String {
    let value = *counter;
    *counter += 1;
    format!("__mita_g{}_{}", value, name)
}

fn is_unquote_marker(name: &str) -> bool {
    matches!(name, "plata" | "nyeplata" | "nyeplatatomo")
}

fn is_unquote_form(expr: &Rc<Expr>) -> bool {
    match expr.as_ref() {
        Expr::Cons { lawa, .. } => lawa
            .get_atom()
            .map(|token| is_unquote_marker(&token.text))
            .unwrap_or(false),
        _ => false,
    }
}


pub struct Compiler {
    func: FuncObject,
    locals: HashMap<String, u16>,
    upvalues: Vec<UpvalueDesc>,
    upvalue_names: HashMap<String, u16>,
    capture_env: Option<CaptureEnv>,
    macros: SharedMacros,
    macro_depth: Rc<Cell<usize>>,
    top_level_origin: bool,
    current_span: (usize, usize),
    current_file: Rc<str>,
    current_module: Option<String>,
    module_defs: HashSet<String>,
    import_cache: HashSet<String>,
    import_stack: Vec<String>,
    next_reg: u8,
    next_cell: u16,
    label_counter: u32,
    pending_jumps: Vec<(usize, String)>,
    labels: HashMap<String, usize>,
    is_toplevel: bool,
}

impl Compiler {
    pub fn new(name: &str, is_toplevel: bool) -> Self {
        Self::new_with_macros(
            name,
            is_toplevel,
            Rc::new(RefCell::new(MacroEnv::new())),
        )
    }

    fn new_with_macros(name: &str, is_toplevel: bool, macros: SharedMacros) -> Self {
        Compiler {
            func: FuncObject {
                name: name.to_string(),
                bytecode: Vec::new(),
                const_pool: Vec::new(),
                num_params: 0,
                num_fixed: 0,
                num_locals: 0,
                used_regs: 0,
                variadic: false,
                upvalues: Vec::new(),
                spans: Vec::new(),
                files: Vec::new(),
                doc: None,
            },
            locals: HashMap::new(),
            upvalues: Vec::new(),
            upvalue_names: HashMap::new(),
            capture_env: None,
            macros,
            macro_depth: Rc::new(Cell::new(0)),
            top_level_origin: is_toplevel,
            current_span: (0, 0),
            current_file: Rc::from("<unknown>"),
            current_module: None,
            module_defs: HashSet::new(),
            import_cache: HashSet::new(),
            import_stack: Vec::new(),
            next_reg: X10,
            next_cell: 0,
            label_counter: 0,
            pending_jumps: Vec::new(),
            labels: HashMap::new(),
            is_toplevel,
        }
    }

    /// Expands top-level `samasada` definitions and macro calls for backends
    /// that consume the AST directly (notably the native backend).
    pub fn expand_toplevel(exprs: &[Rc<Expr>]) -> Result<Vec<Rc<Expr>>, String> {
        let macros = Rc::new(RefCell::new(MacroEnv::new()));
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut compiler = Compiler::new_with_macros("__expand__", true, macros.clone());
            let mut out = Vec::new();
            for expr in exprs {
                if Self::is_macro_definition(expr) {
                    compiler.define_macro(expr.kucha());
                    continue;
                }
                let expanded = compiler.expand_all(expr.clone(), 0);
                if Self::is_macro_definition(&expanded) {
                    compiler.define_macro(expanded.kucha());
                } else {
                    out.push(expanded);
                }
            }
            out
        }));
        outcome.map_err(|payload| {
            if let Some(err) = payload.downcast_ref::<crate::elementary::Error>() {
                err.0.clone()
            } else if let Some(err) = payload.downcast_ref::<&str>() {
                (*err).to_string()
            } else if let Some(err) = payload.downcast_ref::<String>() {
                err.clone()
            } else {
                "macro expansion failed".to_string()
            }
        })
    }

    fn is_macro_definition(expr: &Rc<Expr>) -> bool {
        expr.lawa()
            .get_atom()
            .map(|tok| tok.text == "samasada")
            .unwrap_or(false)
    }

    fn expand_all(&mut self, expr: Rc<Expr>, depth: usize) -> Rc<Expr> {
        let mut expr = expr;
        while let Some(name) = self.macro_head(&expr) {
            if depth >= 128 {
                panic!("macro expansion too deep: {}", name);
            }
            expr = self.expand_macro(&name, expr.kucha());
        }
        if let Expr::Cons { lawa, kucha } = expr.as_ref() {
            if let Some(head) = lawa.get_atom() {
                if head.text == "plata" || head.text == "samasada" {
                    return expr.clone();
                }
            }
            let mut items = Vec::new();
            let mut current = expr.clone();
            let mut proper = true;
            while let Expr::Cons { lawa, kucha } = current.as_ref() {
                items.push(lawa.clone());
                if kucha.is_nil() {
                    break;
                }
                if !matches!(kucha.as_ref(), Expr::Cons { .. }) {
                    proper = false;
                    break;
                }
                current = kucha.clone();
            }
            if proper {
                let expanded: Vec<Rc<Expr>> = items
                    .into_iter()
                    .map(|item| self.expand_all(item, depth + 1))
                    .collect();
                return Self::expr_list(expanded);
            }
            let expanded_head = self.expand_all(lawa.clone(), depth + 1);
            let expanded_tail = self.expand_all(kucha.clone(), depth + 1);
            return upa(expanded_head, expanded_tail);
        }
        expr
    }

    pub fn compile_toplevel(exprs: &[Rc<Expr>]) -> (FuncObject, HashMap<String, Value>) {
        Self::compile_toplevel_named(exprs, "<unknown>")
    }

    pub fn compile_toplevel_named(
        exprs: &[Rc<Expr>],
        file: &str,
    ) -> (FuncObject, HashMap<String, Value>) {
        Self::compile_toplevel_shared_named(
            exprs,
            Rc::new(RefCell::new(MacroEnv::new())),
            file,
        )
    }

    pub fn compile_toplevel_shared(
        exprs: &[Rc<Expr>],
        macros: SharedMacros,
    ) -> (FuncObject, HashMap<String, Value>) {
        Self::compile_toplevel_shared_named(exprs, macros, "<unknown>")
    }

    pub fn compile_toplevel_shared_named(
        exprs: &[Rc<Expr>],
        macros: SharedMacros,
        file: &str,
    ) -> (FuncObject, HashMap<String, Value>) {
        let mut globals = HashMap::new();
        let mut compiler = Compiler::new_with_macros("__toplevel__", true, macros);
        compiler.current_file = Rc::from(file);
        // X10-X17 are reserved for call arguments; keep temps above them.
        compiler.next_reg = X18;

        let len = exprs.len();
        for (i, expr) in exprs.iter().enumerate() {
            if let Expr::Cons { lawa, kucha } = expr.as_ref() {
                if let Some(tok) = lawa.get_atom() {
                    let head = tok.text.as_str();
                    if head == "sada" {
                        let _ = compiler
                            .macros
                            .borrow_mut()
                            .ctx
                            .eval_toplevel(expr.clone());
                        Self::compile_muhe_into(&mut compiler, kucha.clone(), &mut globals);
                        compiler.next_reg = X18;
                        continue;
                    }
                    if head == "samasada" {
                        compiler.define_macro(kucha.clone());
                        compiler.next_reg = X18;
                        continue;
                    }
                    if head == "tigasada" {
                        compiler.compile_module(kucha.clone(), &mut globals);
                        compiler.next_reg = X18;
                        continue;
                    }
                    if head == "movoin" {
                        compiler.import_file(kucha.clone(), &mut globals);
                        compiler.next_reg = X18;
                        continue;
                    }
                    if head == "valomovo" {
                        compiler.next_reg = X18;
                        continue;
                    }
                }
            }
            let is_last = i == len - 1;
            let result_reg = compiler.compile_expr(expr.clone(), is_last);
            if is_last {
                compiler.emit_ret(result_reg);
            } else {
                // Clear discarded top-level temporaries so they cannot keep
                // otherwise-dead values alive across GC-safe points.
                for reg in X3..64 {
                    compiler.emit_mv(reg, X0);
                }
            }
            // Reclaim temporaries between top-level forms: their results are
            // discarded, and registers are encoded in 6 bits (0-63).
            compiler.next_reg = X18;
        }

        // Ensure toplevel always ends with RET
        if compiler.func.bytecode.is_empty() {
            compiler.emit_ret(X0);
        } else {
            let last_inst = compiler.func.bytecode.last().unwrap();
            let op = decode_op(*last_inst);
            if op != OP_RET {
                compiler.emit_ret(X0);
            }
        }
        compiler.resolve_labels();
        compiler.func.num_locals = compiler.next_cell;
        (compiler.func, globals)
    }

    fn module_global_name(&self, name: &str) -> String {
        match &self.current_module {
            Some(module) if !name.contains('/') => format!("{}/{}", module, name),
            _ => name.to_string(),
        }
    }

    fn module_names(body: &Rc<Expr>) -> HashSet<String> {
        let mut names = HashSet::new();
        let forms = match type_hint::proper_list(body.as_ref()) {
            Some(forms) => forms,
            None => return names,
        };
        for form in forms {
            let Some(head) = form.lawa().get_atom() else {
                continue;
            };
            match head.text.as_str() {
                "sada" => {
                    let mut current = form.kucha().lawa();
                    while !current.is_nil() {
                        let def = current.lawa();
                        if let Some(name) = def.lawa().get_atom() {
                            names.insert(name.text.clone());
                        }
                        current = current.kucha();
                    }
                }
                "movo" => {
                    let mut current = form.kucha();
                    while !current.is_nil() {
                        if let Some(name) = current.lawa().get_atom() {
                            names.insert(name.text.clone());
                        }
                        current = current.kucha();
                        if !current.is_nil() {
                            current = current.kucha();
                        }
                    }
                }
                _ => {}
            }
        }
        names
    }

    fn import_candidates(importer: Option<&Path>, path: &str) -> Vec<PathBuf> {
        let direct = PathBuf::from(path);
        if direct.is_absolute() {
            return vec![direct];
        }
        let mut candidates = Vec::new();
        if let Some(importer) = importer {
            if let Some(parent) = importer.parent() {
                if !parent.as_os_str().is_empty() {
                    candidates.push(parent.join(path));
                }
            }
        }
        candidates.push(direct);
        if let Ok(search) = std::env::var("MITA_PATH") {
            for dir in search.split(':').filter(|dir| !dir.is_empty()) {
                candidates.push(PathBuf::from(dir).join(path));
            }
        }
        candidates
    }

    /// Resolve an import using the same search order as `movoin`: the
    /// importing file's directory, the current directory, then `MITA_PATH`.
    pub fn resolve_import_path(importer: Option<&Path>, path: &str) -> Option<PathBuf> {
        Self::import_candidates(importer, path)
            .into_iter()
            .find(|candidate| candidate.is_file())
            .map(|candidate| {
                std::fs::canonicalize(&candidate).unwrap_or(candidate)
            })
    }

    fn resolve_import(path: &str, importer: Option<&Path>) -> PathBuf {
        let candidates = Self::import_candidates(importer, path);
        if let Some(resolved) = Self::resolve_import_path(importer, path) {
            return resolved;
        }
        let searched = candidates
            .iter()
            .map(|candidate| candidate.display().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        panic!("movoin: failed to find '{}' (searched: {})", path, searched);
    }

    fn import_file(&mut self, args: Rc<Expr>, globals: &mut HashMap<String, Value>) {
        let path = args
            .lawa()
            .get_atom()
            .filter(|tok| tok.typ == crate::token::TokenType::String)
            .unwrap_or_else(|| panic!("movoin: expected a string path"))
            .text
            .clone();
        let importer = Path::new(&*self.current_file);
        let resolved = Self::resolve_import(&path, Some(importer));
        let key = resolved.display().to_string();
        if let Some(position) = self.import_stack.iter().position(|entry| entry == &key) {
            let mut chain = self.import_stack[position..].to_vec();
            chain.push(key);
            panic!("movoin: circular import: {}", chain.join(" -> "));
        }
        if !self.import_cache.insert(key.clone()) {
            return;
        }
        let source = std::fs::read_to_string(&resolved)
            .unwrap_or_else(|err| panic!("movoin: failed to read {}: {}", resolved.display(), err));
        let exprs = Self::parse_source(&source);
        let mut body = Rc::new(Expr::Nil);
        for expr in exprs.into_iter().rev() {
            body = upa(expr, body);
        }
        let previous_file = self.current_file.clone();
        self.current_file = Rc::from(key.as_str());
        self.import_stack.push(key);
        self.compile_module_forms(body, globals, true);
        self.import_stack.pop();
        self.current_file = previous_file;
    }

    fn parse_source(source: &str) -> Vec<Rc<Expr>> {
        let mut parser = Parser::new(source);
        let mut exprs = Vec::new();
        loop {
            match parser.skip_space() {
                '\n' => continue,
                '\0' => break,
                _ => {}
            }
            exprs.push(parser.list());
        }
        exprs
    }

    fn compile_module(&mut self, body: Rc<Expr>, globals: &mut HashMap<String, Value>) {
        let name = body
            .lawa()
            .get_atom()
            .expect("module: expected a module name")
            .text
            .clone();
        if name.contains('/') {
            panic!("module: name cannot contain '/'");
        }
        let module_body = body.kucha();
        let saved_module = self.current_module.replace(name);
        let saved_defs = std::mem::replace(
            &mut self.module_defs,
            Self::module_names(&module_body),
        );
        self.compile_module_forms(module_body, globals, false);
        self.current_module = saved_module;
        self.module_defs = saved_defs;
    }

    fn compile_module_forms(
        &mut self,
        body: Rc<Expr>,
        globals: &mut HashMap<String, Value>,
        allow_module: bool,
    ) {
        let forms = type_hint::proper_list(body.as_ref())
            .unwrap_or_else(|| panic!("module: expected a proper body"));
        for form in forms {
            if let Some(head) = form.lawa().get_atom() {
                match head.text.as_str() {
                    "sada" => {
                        if allow_module {
                            let _ = self.macros.borrow_mut().ctx.eval_toplevel(form.clone());
                        }
                        Self::compile_muhe_into(self, form.kucha(), globals);
                        self.next_reg = X18;
                        continue;
                    }
                    "samasada" => {
                        self.define_macro(form.kucha());
                        self.next_reg = X18;
                        continue;
                    }
                    "tigasada" => {
                        if allow_module {
                            self.compile_module(form.kucha(), globals);
                            self.next_reg = X18;
                            continue;
                        }
                        panic!("tigasada: nested modules are not supported");
                    }
                    "movoin" => {
                        self.import_file(form.kucha(), globals);
                        self.next_reg = X18;
                        continue;
                    }
                    "valomovo" => {
                        self.next_reg = X18;
                        continue;
                    }
                    _ => {}
                }
            }
            let _ = self.compile_expr(form, false);
            self.next_reg = X18;
        }
    }

    fn compile_muhe_into(compiler: &mut Compiler, body: Rc<Expr>, globals: &mut HashMap<String, Value>) {
        let mut current = body.lawa();
        while !current.is_nil() {
            let def = current.lawa();
            let name_tok = def.lawa().get_atom().expect("sada: expected symbol");
            let name = name_tok.text.clone();
            compiler.module_defs.insert(name.clone());
            let global_name = compiler.module_global_name(&name);
            let lambda = def.kucha().lawa();

            let func_compiler = compiler.compile_lambda(&global_name, lambda, false);
            let idx = compiler.func.const_pool.len();
            compiler.func.const_pool.push(Value::Closure(Rc::new(Closure {
                func: Rc::new(func_compiler),
                upvalues: Vec::new(),
            })));

            let target_reg = X3;
            compiler.emit_make_closure(target_reg, idx as u32);

            let name_idx = compiler.add_const(Value::Symbol(global_name.clone().into()));
            compiler.emit_defglobal(target_reg, name_idx as u32);

            globals.insert(global_name, Value::Nil);

            current = current.kucha();
        }
    }

    fn compile_lambda(
        &mut self,
        name: &str,
        lambda: Rc<Expr>,
        top_level_origin: bool,
    ) -> FuncObject {
        let mut compiler =
            Compiler::new_with_macros(name, false, self.macros.clone());
        compiler.macro_depth = self.macro_depth.clone();
        compiler.top_level_origin = top_level_origin;
        compiler.current_module = self.current_module.clone();
        compiler.module_defs = self.module_defs.clone();
        compiler.current_file = self.current_file.clone();

        let mut bindings = HashMap::new();
        for (name, &reg) in &self.locals {
            bindings.insert(name.clone(), UpvalueSource::Local(reg));
        }
        for (name, &idx) in &self.upvalue_names {
            bindings
                .entry(name.clone())
                .or_insert(UpvalueSource::Upvalue(idx));
        }
        let inherited: Vec<(String, UpvalueSource)> = self
            .capture_env
            .as_ref()
            .map(|env| {
                env.bindings
                    .iter()
                    .map(|(name, source)| (name.clone(), *source))
                    .collect()
            })
            .unwrap_or_default();
        for (name, source) in inherited {
            if bindings.contains_key(&name) {
                continue;
            }
            let parent_idx = self.ensure_upvalue(&name, source);
            bindings.insert(name, UpvalueSource::Upvalue(parent_idx));
        }
        compiler.capture_env = Some(CaptureEnv { bindings });

        let formals = lambda.kucha().lawa();
        let mut body_forms = Vec::new();
        let mut body_cursor = lambda.kucha().kucha();
        while !body_cursor.is_nil() {
            body_forms.push(body_cursor.lawa());
            body_cursor = body_cursor.kucha();
        }
        let mut doc = None;
        if body_forms.len() >= 2 {
            if let Some(tok) = body_forms[0].get_atom() {
                if tok.typ == TokenType::String {
                    doc = Some(tok.text.clone());
                    body_forms.remove(0);
                }
            }
        }
        let body = if body_forms.is_empty() {
            Rc::new(Expr::Nil)
        } else if body_forms.len() == 1 {
            body_forms.remove(0)
        } else {
            upa(tiga_expr(make_tiga("in")), Self::expr_list(body_forms))
        };
        let mut required = 0usize;
        let mut num_fixed = 0usize;
        let mut variadic = false;
        let mut keyword_mode = false;
        let mut keyword_names = Vec::new();
        let mut keyword_rest_slot = None;
        if formals.is_atom() {
            let tok = formals
                .get_atom()
                .filter(|tok| tok.typ == TokenType::Tiga)
                .expect("lambda: expected param");
            let slot = compiler.alloc_local();
            compiler.emit_storecell(slot, X10);
            compiler.locals.insert(tok.text.clone(), slot);
            variadic = true;
        } else {
            let mut f = formals;
            let mut optional = false;
            let mut explicit_rest = false;
            while matches!(f.as_ref(), Expr::Cons { .. }) {
                let tok = f
                    .lawa()
                    .get_atom()
                    .filter(|tok| tok.typ == TokenType::Tiga)
                    .expect("lambda: expected param");
                match tok.text.as_str() {
                    "&kucha" => {
                        optional = true;
                        f = f.kucha();
                        continue;
                    }
                    "&sama" => {
                        keyword_mode = true;
                        variadic = true;
                        f = f.kucha();
                        continue;
                    }
                    "&key" => panic!("lambda: &key is not supported; use &sama"),
                    "&tiga" => {
                        if keyword_mode {
                            panic!("lambda: &tiga cannot be combined with &sama");
                        }
                        let rest_tail = f.kucha();
                        let rest = rest_tail
                            .lawa()
                            .get_atom()
                            .filter(|tok| tok.typ == TokenType::Tiga)
                            .expect("lambda: &tiga needs a name");
                        if !rest_tail.kucha().is_nil() {
                            panic!("lambda: &tiga must be the last formal");
                        }
                        let slot = compiler.alloc_local();
                        compiler.emit_storecell(slot, X10 + num_fixed as u8);
                        compiler.locals.insert(rest.text.clone(), slot);
                        variadic = true;
                        explicit_rest = true;
                        break;
                    }
                    _ => {}
                }
                if keyword_mode {
                    keyword_names.push(tok.text.clone());
                    f = f.kucha();
                    continue;
                }
                let slot = compiler.alloc_local();
                compiler.emit_storecell(slot, X10 + num_fixed as u8);
                compiler.locals.insert(tok.text.clone(), slot);
                num_fixed += 1;
                if !optional {
                    required += 1;
                }
                f = f.kucha();
            }
            if !explicit_rest {
                if keyword_mode {
                    if !f.is_nil() {
                        panic!("lambda: keyword parameters must end the formal list");
                    }
                    let slot = compiler.alloc_local();
                    compiler.emit_storecell(slot, X10 + num_fixed as u8);
                    keyword_rest_slot = Some(slot);
                } else if let Some(tok) = f.get_atom().filter(|tok| tok.typ == TokenType::Tiga) {
                    let slot = compiler.alloc_local();
                    compiler.emit_storecell(slot, X10 + num_fixed as u8);
                    compiler.locals.insert(tok.text.clone(), slot);
                    variadic = true;
                } else if !f.is_nil() {
                    panic!("lambda: expected parameter or dotted rest");
                }
            }
        }
        compiler.func.variadic = variadic;
        compiler.func.num_params = required as u8;
        compiler.func.num_fixed = num_fixed as u8;
        compiler.next_reg = X18;
        if keyword_mode {
            let rest_slot = keyword_rest_slot.expect("keyword rest slot");
            let kw_ref = Self::builtin_index("kw-ref").expect("kw-ref builtin");
            for name in keyword_names {
                let rest_reg = compiler.alloc_temp();
                compiler.emit_loadcell(rest_reg, rest_slot as u32);
                let key_idx = compiler.add_const(Value::Symbol(format!("&{}", name).into()));
                let key_reg = compiler.alloc_temp();
                compiler.emit_li(key_reg, key_idx as u32);
                let func_idx = compiler.add_const(Value::Builtin(kw_ref));
                let func_reg = compiler.alloc_temp();
                compiler.emit_li(func_reg, func_idx as u32);
                compiler.emit_mv(X10, rest_reg);
                compiler.emit_mv(X11, key_reg);
                let result = compiler.alloc_temp();
                compiler.emit_call(result, func_reg, 2);
                let slot = compiler.alloc_local();
                compiler.emit_storecell(slot, result);
                compiler.locals.insert(name, slot);
            }
            compiler.next_reg = X18;
        }
        compiler.next_reg = X18;

        let result_reg = compiler.compile_expr(body, true);
        compiler.emit_ret(result_reg);
        compiler.resolve_labels();
        compiler.func.num_locals = compiler.next_cell;
        compiler.func.used_regs = compiler.next_reg;
        compiler.func.upvalues = compiler.upvalues.clone();
        compiler.func.doc = doc;
        compiler.func
    }

    fn compile_expr(&mut self, mut expr: Rc<Expr>, is_tail: bool) -> u8 {
        let start_depth = self.macro_depth.get();
        while let Some(name) = self.macro_head(&expr) {
            if self.macro_depth.get() >= 128 {
                panic!("macro expansion too deep: {}", name);
            }
            self.macro_depth.set(self.macro_depth.get() + 1);
            let args = expr.kucha();
            expr = self.expand_macro(&name, args);
        }

        let saved_span = self.current_span;
        if let Some(span) = Self::expr_span(&expr) {
            self.current_span = span;
        }

        let result = match expr.as_ref() {
            Expr::Nil => {
                let reg = self.alloc_temp();
                self.emit_mv(reg, X0);
                reg
            }
            Expr::Atom(tok) => {
                match tok.typ {
                    crate::token::TokenType::Number => {
                        let reg = self.alloc_temp();
                        let idx = self.add_const(Value::Number(tok.num));
                        self.emit_li(reg, idx as u32);
                        reg
                    }
                    crate::token::TokenType::Char => {
                        let reg = self.alloc_temp();
                        let idx = self.add_const(Value::Char(tok.ch));
                        self.emit_li(reg, idx as u32);
                        reg
                    }
                    crate::token::TokenType::String => {
                        let reg = self.alloc_temp();
                        let idx = self.add_const(Value::String(tok.text.clone().into()));
                        self.emit_li(reg, idx as u32);
                        reg
                    }
                    crate::token::TokenType::Float => {
                        let reg = self.alloc_temp();
                        let idx = self.add_const(Value::Float(tok.float));
                        self.emit_li(reg, idx as u32);
                        reg
                    }
                    _ => {
                        let text = tok.text.clone();
                        if text.len() > 1 && text.starts_with('&') {
                            let reg = self.alloc_temp();
                            let idx = self.add_const(Value::Symbol(text.into()));
                            self.emit_li(reg, idx as u32);
                            reg
                        } else if let Some(&slot) = self.locals.get(&text) {
                            let reg = self.alloc_temp();
                            self.emit_loadcell(reg, slot as u32);
                            reg
                        } else if let Some(&idx) = self.upvalue_names.get(&text) {
                            let reg = self.alloc_temp();
                            self.emit_getupval(reg, idx as u32);
                            reg
                        } else if let Some(idx) = self.resolve_upvalue(&text) {
                            let reg = self.alloc_temp();
                            self.emit_getupval(reg, idx as u32);
                            reg
                        } else {
                            let reg = self.alloc_temp();
                            if let Some(val) = Self::predefined_value(&text) {
                                let idx = self.add_const(val);
                                self.emit_li(reg, idx as u32);
                            } else {
                                let global_name = if self.module_defs.contains(&text) {
                                    self.module_global_name(&text)
                                } else {
                                    text
                                };
                                let name_idx = self.add_const(Value::Symbol(global_name.into()));
                                self.emit_getglobal(reg, name_idx as u32);
                            }
                            reg
                        }
                    }
                }
            }
            Expr::Cons { lawa, kucha } => {
                if let Some(op_tok) = lawa.get_atom() {
                    if op_tok.typ == TokenType::Tiga {
                    match op_tok.text.as_str() {
                        "plata" => {
                            let quoted = kucha.lawa();
                            let val = Self::expr_to_value(&quoted);
                            let reg = self.alloc_temp();
                            let idx = self.add_const(val);
                            self.emit_li(reg, idx as u32);
                            reg
                        }
                        "platashato" => {
                            panic!("platashato is only supported in macro definitions")
                        }
                        "nyeplata" | "nyeplatatomo" => {
                            panic!("nyeplata outside platashato")
                        }
                        "samasada" => panic!("samasada must be at top level"),
                        "sada" => panic!(
                            "sada must be at top level or lead an internal definition block in `in`"
                        ),
                        "tigasada" => panic!("tigasada must be at top level"),
                        "movoin" => panic!("movoin must be at top level"),
                        "valomovo" => panic!("valomovo must be at top level"),
                        "ka" => {
                            self.compile_if(kucha.clone(), is_tail)
                        }
                        "zido" => {
                            self.compile_let(kucha.clone(), is_tail)
                        }
                        "zidokuzi" => {
                            self.compile_letrec(kucha.clone(), is_tail)
                        }
                        "domusi" => {
                            self.compile_while(kucha.clone())
                        }
                        "dalasi" => {
                            self.compile_case(kucha.clone(), is_tail)
                        }
                        "tigadala" => {
                            self.compile_match(kucha.clone(), is_tail)
                        }
                        "zidodomu" => {
                            self.compile_do(kucha.clone(), is_tail)
                        }
                        "muhemovo" => {
                            self.compile_muhemovo(kucha.clone(), is_tail)
                        }
                        "in" => {
                            self.compile_progn(kucha.clone(), is_tail)
                        }
                        "dala" => {
                            self.compile_cond(kucha.clone(), is_tail)
                        }
                        "movo" => {
                            self.compile_setq(kucha.clone(), is_tail)
                        }
                        "platasi" => self.compile_guard(kucha.clone()),
                        "plataunta" => self.compile_unwind_protect(kucha.clone()),
                        "upano" => self.compile_raise(kucha.clone()),
                        "sama" => {
                            let args = type_hint::proper_list(kucha.as_ref()).unwrap_or_else(|| {
                                panic!("type hint: expected a proper argument list")
                            });
                            match type_hint::parse_sama(&args) {
                                Ok(type_hint::SamaForm::Hint(inner)) => {
                                    self.compile_expr(inner, is_tail)
                                }
                                Ok(type_hint::SamaForm::Declare) => {
                                    let reg = self.alloc_temp();
                                    let idx = self.add_const(Value::Nil);
                                    self.emit_li(reg, idx as u32);
                                    reg
                                }
                                Err(msg) => panic!("type hint: {}", msg),
                            }
                        }
                        "muhe" => {
                            let reg = self.alloc_temp();
                            let idx = self.func.const_pool.len();
                            let func = self.compile_lambda("lambda", expr, false);
                            self.func.const_pool.push(Value::Closure(Rc::new(Closure {
                                func: Rc::new(func),
                                upvalues: Vec::new(),
                            })));
                            self.emit_make_closure(reg, idx as u32);
                            reg
                        }
                        _ => {
                            self.compile_call(&op_tok.text, kucha.clone(), is_tail)
                        }
                    }
                    } else {
                        self.compile_dynamic_call(lawa.clone(), kucha.clone(), is_tail)
                    }
                } else {
                    self.compile_dynamic_call(lawa.clone(), kucha.clone(), is_tail)
                }
            }
        };
        self.current_span = saved_span;
        self.macro_depth.set(start_depth);
        result
    }

    fn expr_span(expr: &Expr) -> Option<(usize, usize)> {
        let (line, col) = match expr {
            Expr::Atom(tok) => (tok.line, tok.col),
            Expr::Cons { lawa, .. } => {
                let tok = lawa.get_atom()?;
                (tok.line, tok.col)
            }
            Expr::Nil => return None,
        };
        if line == 0 {
            None
        } else {
            Some((line, col))
        }
    }

    fn compile_dynamic_call(&mut self, head: Rc<Expr>, args: Rc<Expr>, is_tail: bool) -> u8 {
        let mut argc = 0;
        let mut current = args;
        let mut arg_regs = Vec::new();
        while !current.is_nil() {
            let arg_reg = self.compile_expr(current.lawa(), false);
            arg_regs.push(arg_reg);
            argc += 1;
            current = current.kucha();
        }

        let func_reg = self.compile_expr(head, false);

        let call_reg = if func_reg >= X10 && func_reg < X10 + argc as u8 {
            self.emit_mv(X3, func_reg);
            X3
        } else {
            func_reg
        };

        for (i, arg_reg) in arg_regs.iter().enumerate() {
            if *arg_reg != X10 + i as u8 {
                self.emit_mv(X10 + i as u8, *arg_reg);
            }
        }

        let result_reg = self.alloc_temp();
        if is_tail && !self.is_toplevel {
            self.emit_tail(call_reg, argc as u8);
        } else {
            self.emit_call(result_reg, call_reg, argc as u8);
        }
        // Argument and callee temporaries are dead once the call returns;
        // only the result register stays live.
        self.next_reg = result_reg.saturating_add(1);
        result_reg
    }

    fn make_thunk(body: Rc<Expr>) -> Rc<Expr> {
        upa(
            tiga_expr(make_tiga("muhe")),
            upa(Rc::new(Expr::Nil), upa(body, Rc::new(Expr::Nil))),
        )
    }

    fn compile_thunk(&mut self, name: &str, body: Rc<Expr>) -> u8 {
        let lambda = Self::make_thunk(body);
        let func = self.compile_lambda(name, lambda, self.top_level_origin);
        let idx = self.func.const_pool.len();
        self.func.const_pool.push(Value::Closure(Rc::new(Closure {
            func: Rc::new(func),
            upvalues: Vec::new(),
        })));
        let reg = self.alloc_temp();
        self.emit_make_closure(reg, idx as u32);
        reg
    }

    fn compile_guard(&mut self, args: Rc<Expr>) -> u8 {
        let parts = type_hint::proper_list(args.as_ref())
            .unwrap_or_else(|| panic!("guard: expected (handler body)"));
        if parts.len() != 2 {
            panic!("guard: expected handler and body");
        }
        let handler = self.compile_expr(parts[0].clone(), false);
        let body = self.compile_thunk("guard_body", parts[1].clone());
        let result = self.alloc_temp();
        self.emit_guard(result, handler, body);
        result
    }

    fn compile_unwind_protect(&mut self, args: Rc<Expr>) -> u8 {
        let parts = type_hint::proper_list(args.as_ref())
            .unwrap_or_else(|| panic!("unwind_protect: expected (body cleanup)"));
        if parts.len() != 2 {
            panic!("unwind_protect: expected body and cleanup");
        }
        let body = self.compile_thunk("unwind_body", parts[0].clone());
        let cleanup = self.compile_thunk("unwind_cleanup", parts[1].clone());
        let result = self.alloc_temp();
        self.emit_unwind_protect(result, body, cleanup);
        result
    }

    fn compile_raise(&mut self, args: Rc<Expr>) -> u8 {
        let parts = type_hint::proper_list(args.as_ref())
            .unwrap_or_else(|| panic!("raise: expected one value"));
        if parts.len() != 1 {
            panic!("raise: expected exactly one value");
        }
        let value = self.compile_expr(parts[0].clone(), false);
        self.emit_raise(value);
        X0
    }

    fn compile_if(&mut self, args: Rc<Expr>, is_tail: bool) -> u8 {
        let test_expr = args.lawa();
        let rest = args.kucha();
        let then_expr = rest.lawa();
        let else_expr = rest.kucha().lawa();

        let result = self.alloc_temp();
        self.next_reg = result.saturating_add(1);
        let test_reg = self.compile_expr(test_expr, false);
        let else_label = self.new_label();
        self.emit_branch_if_false(test_reg, &else_label);

        if is_tail && !self.is_toplevel {
            self.next_reg = result;
            let then_reg = self.compile_expr(then_expr, is_tail);
            if then_reg != result {
                self.emit_mv(result, then_reg);
            }
            let then_has_ret = self.func.bytecode.last()
                .map(|i| {
                    let op = decode_op(*i);
                    op == OP_TAIL || op == OP_RET
                })
                .unwrap_or(false);
            if !then_has_ret {
                self.emit_ret(result);
            }

            self.emit_label(&else_label);
            self.next_reg = result;
            let else_reg = self.compile_expr(else_expr, is_tail);
            if else_reg != result {
                self.emit_mv(result, else_reg);
            }
            let else_has_ret = self.func.bytecode.last()
                .map(|i| {
                    let op = decode_op(*i);
                    op == OP_TAIL || op == OP_RET
                })
                .unwrap_or(false);
            if !else_has_ret {
                self.emit_ret(result);
            }
            return result;
        }

        let end_label = self.new_label();
        self.next_reg = result;
        let then_reg = self.compile_expr(then_expr, is_tail);
        if then_reg != result {
            self.emit_mv(result, then_reg);
        }
        self.emit_j(&end_label);

        self.emit_label(&else_label);
        self.next_reg = result;
        let else_reg = self.compile_expr(else_expr, is_tail);
        if else_reg != result {
            self.emit_mv(result, else_reg);
        }
        self.emit_label(&end_label);
        result
    }

    fn expr_list(items: Vec<Rc<Expr>>) -> Rc<Expr> {
        items.into_iter().rev().fold(Rc::new(Expr::Nil), |cdr, item| {
            upa(item, cdr)
        })
    }

    fn compile_let(&mut self, args: Rc<Expr>, is_tail: bool) -> u8 {
        let bindings = args.lawa();

        if let Some(name_tok) = bindings.get_atom() {
            let actual = args.kucha().lawa();
            let body = args.kucha().kucha().lawa();
            let mut vars = Vec::new();
            let mut inits = Vec::new();
            let mut current = actual;
            while !current.is_nil() {
                let binding = current.lawa();
                let var = binding
                    .lawa()
                    .get_atom()
                    .expect("named zido: expected var")
                    .clone();
                vars.push(var);
                inits.push(binding.kucha().lawa());
                current = current.kucha();
            }

            let formals = Self::expr_list(
                vars.into_iter().map(|tok| Rc::new(Expr::Atom(tok))).collect(),
            );
            let lambda = upa(
                tiga_expr(make_tiga("muhe")),
                upa(formals, Self::expr_list(vec![body])),
            );
            let name_expr = Rc::new(Expr::Atom(name_tok));
            let binding = upa(name_expr.clone(), Self::expr_list(vec![lambda]));
            let call = upa(name_expr, Self::expr_list(inits));
            let letrec_args = upa(
                Self::expr_list(vec![binding]),
                Self::expr_list(vec![call]),
            );
            return self.compile_letrec(letrec_args, is_tail);
        }

        let body = args.kucha().lawa();

        let mut saved = Vec::new();
        let mut allocated = Vec::new();
        let base = self.next_reg;
        let mut current = bindings;
        while !current.is_nil() {
            let binding = current.lawa();
            let pattern = binding.lawa();
            let val_expr = binding.kucha().lawa();

            let val_reg = self.compile_expr(val_expr, false);
            self.bind_pattern(&pattern, val_reg, &mut saved, &mut allocated);
            self.next_reg = base;

            current = current.kucha();
        }

        let result = self.compile_expr(body, is_tail);
        for slot in allocated {
            self.emit_dropcell(slot);
        }

        for (name, previous) in saved.into_iter().rev() {
            match previous {
                Some(reg) => {
                    self.locals.insert(name, reg);
                }
                None => {
                    self.locals.remove(&name);
                }
            }
        }

        self.next_reg = result.saturating_add(1);
        result
    }

    fn compile_letrec(&mut self, args: Rc<Expr>, is_tail: bool) -> u8 {
        let bindings = args.lawa();
        let body = args.kucha().lawa();

        let mut saved = Vec::new();
        let mut inits = Vec::new();
        let mut current = bindings;
        let base = self.next_reg;
        while !current.is_nil() {
            let binding = current.lawa();
            let var_tok = binding
                .lawa()
                .get_atom()
                .expect("letrec: expected var")
                .clone();
            let init = binding.kucha().lawa();
            let slot = self.alloc_local();
            let previous = self.locals.insert(var_tok.text.clone(), slot);
            saved.push((var_tok.text.clone(), previous));
            inits.push((slot, init));
            current = current.kucha();
        }

        let slots: Vec<u16> = inits.iter().map(|(slot, _)| *slot).collect();
        for (slot, init) in inits {
            let value = self.compile_expr(init, false);
            self.emit_storecell(slot, value);
            self.next_reg = base;
        }

        let result = self.compile_expr(body, is_tail);
        for slot in slots {
            self.emit_dropcell(slot);
        }

        for (name, previous) in saved.into_iter().rev() {
            match previous {
                Some(reg) => {
                    self.locals.insert(name, reg);
                }
                None => {
                    self.locals.remove(&name);
                }
            }
        }

        self.next_reg = result.saturating_add(1);
        result
    }

    fn compile_case(&mut self, args: Rc<Expr>, _is_tail: bool) -> u8 {
        let key_expr = args.lawa();
        let clauses = args.kucha();
        let end = self.new_label();
        let result = self.alloc_temp();
        self.emit_mv(result, X0);
        let key_reg = self.compile_expr(key_expr, false);
        let clause_base = key_reg.saturating_add(1);

        let mut current = clauses;
        while !current.is_nil() {
            self.next_reg = clause_base;
            let clause = current.lawa();
            let remaining = current.kucha();
            let head_is_else = clause
                .lawa()
                .get_atom()
                .map(|tok| tok.text == "else")
                .unwrap_or(false);
            let is_bare_expr = clause.is_atom()
                || !matches!(clause.lawa().as_ref(), Expr::Cons { .. });
            if head_is_else || is_bare_expr {
                let expr = if head_is_else {
                    clause.kucha().lawa()
                } else {
                    clause.clone()
                };
                let reg = self.compile_expr(expr, false);
                if reg != result {
                    self.emit_mv(result, reg);
                }
                self.emit_j(&end);
                break;
            }

            let datums = clause.lawa();
            let expr = clause.kucha().lawa();
            let clause_label = self.new_label();
            let next_label = self.new_label();
            let mut d = datums;
            while !d.is_nil() {
                let datum_expr = d.lawa();
                let datum_value = if Self::is_quote_form(&datum_expr) {
                    Self::expr_to_value(&datum_expr.kucha().lawa())
                } else {
                    Self::expr_to_value(&datum_expr)
                };
                let const_reg = self.alloc_temp();
                let idx = self.add_const(datum_value);
                self.emit_li(const_reg, idx as u32);
                let cmp_reg = self.alloc_temp();
                self.emit_seq(cmp_reg, key_reg, const_reg);
                self.emit_branch_if_true(cmp_reg, &clause_label);
                d = d.kucha();
            }
            self.emit_j(&next_label);
            self.emit_label(&clause_label);
            self.next_reg = result;
            let reg = self.compile_expr(expr, false);
            if reg != result {
                self.emit_mv(result, reg);
            }
            self.emit_j(&end);
            self.emit_label(&next_label);
            if remaining.is_nil() {
                break;
            }
            current = remaining;
        }

        self.emit_label(&end);
        self.next_reg = result.saturating_add(1);
        result
    }

    fn bind_pattern(
        &mut self,
        pattern: &Rc<Expr>,
        value_reg: u8,
        saved: &mut Vec<(String, Option<u16>)>,
        allocated: &mut Vec<u16>,
    ) {
        match pattern.as_ref() {
            Expr::Nil => {}
            Expr::Atom(tok) if tok.typ == TokenType::Tiga => {
                let slot = self.alloc_local();
                self.emit_storecell(slot, value_reg);
                allocated.push(slot);
                let previous = self.locals.insert(tok.text.clone(), slot);
                saved.push((tok.text.clone(), previous));
            }
            Expr::Cons { lawa, kucha } => {
                let car_reg = self.alloc_temp();
                self.emit_car(car_reg, value_reg);
                self.bind_pattern(lawa, car_reg, saved, allocated);
                let cdr_reg = self.alloc_temp();
                self.emit_cdr(cdr_reg, value_reg);
                self.bind_pattern(kucha, cdr_reg, saved, allocated);
            }
            _ => panic!("zido: invalid binding pattern"),
        }
    }

    fn emit_builtin1(&mut self, name: &str, arg_reg: u8) -> u8 {
        let idx = Self::builtin_index(name).expect("builtin for tigadala");
        let func_reg = self.alloc_temp();
        let func_idx = self.add_const(Value::Builtin(idx));
        self.emit_li(func_reg, func_idx as u32);
        self.emit_mv(X10, arg_reg);
        let result = self.alloc_temp();
        self.emit_call(result, func_reg, 1);
        result
    }

    fn bind_match_var(
        &mut self,
        name: &str,
        value_reg: u8,
        saved: &mut Vec<(String, Option<u16>)>,
        allocated: &mut Vec<u16>,
    ) {
        let slot = self.alloc_local();
        self.emit_storecell(slot, value_reg);
        allocated.push(slot);
        let previous = self.locals.insert(name.to_string(), slot);
        saved.push((name.to_string(), previous));
    }

    fn is_literal_match_symbol(name: &str) -> bool {
        matches!(
            name,
            "da" | "nye" | "nil" | "nya" | "unu" | "du" | "unudu" | "dudu" | "mani"
        )
    }

    fn emit_match_literal(&mut self, value: Value, value_reg: u8, fail_label: &str) {
        let literal_reg = self.alloc_temp();
        let idx = self.add_const(value);
        self.emit_li(literal_reg, idx as u32);
        let cmp = self.alloc_temp();
        self.emit_seq(cmp, value_reg, literal_reg);
        self.emit_branch_if_false(cmp, fail_label);
    }

    fn compile_match_pattern(
        &mut self,
        pattern: &Rc<Expr>,
        value_reg: u8,
        fail_label: &str,
        saved: &mut Vec<(String, Option<u16>)>,
        allocated: &mut Vec<u16>,
    ) {
        match pattern.as_ref() {
            Expr::Nil => {
                self.emit_match_literal(Value::Nil, value_reg, fail_label);
            }
            Expr::Atom(tok) => {
                if tok.text == "_" {
                    return;
                }
                let literal = match tok.typ {
                    TokenType::Number | TokenType::Float | TokenType::Char | TokenType::String => {
                        true
                    }
                    TokenType::Tiga => Self::is_literal_match_symbol(&tok.text),
                    _ => true,
                };
                if !literal {
                    self.bind_match_var(&tok.text, value_reg, saved, allocated);
                    return;
                }
                let value = Self::expr_to_value(pattern);
                self.emit_match_literal(value, value_reg, fail_label);
            }
            Expr::Cons { lawa, kucha } => {
                if let Some(head) = lawa.get_atom() {
                    if head.text == "plata" {
                        let value = Self::expr_to_value(&kucha.lawa());
                        self.emit_match_literal(value, value_reg, fail_label);
                        return;
                    }
                    if head.text == "?" {
                        let parts = type_hint::proper_list(pattern.as_ref())
                            .unwrap_or_else(|| panic!("tigadala: malformed ? pattern"));
                        if parts.len() < 2 || parts.len() > 3 {
                            panic!("tigadala: ? expects a name and optional subpattern");
                        }
                        let name = parts[1]
                            .get_atom()
                            .filter(|tok| tok.typ == TokenType::Tiga)
                            .expect("tigadala: ? name must be a symbol")
                            .text
                            .clone();
                        self.bind_match_var(&name, value_reg, saved, allocated);
                        if let Some(subpattern) = parts.get(2) {
                            self.compile_match_pattern(
                                subpattern,
                                value_reg,
                                fail_label,
                                saved,
                                allocated,
                            );
                        }
                        return;
                    }
                }
                let base = self.next_reg;
                let cons_check = self.emit_builtin1("upasi", value_reg);
                self.emit_branch_if_false(cons_check, fail_label);
                let car_reg = self.alloc_temp();
                self.emit_car(car_reg, value_reg);
                self.compile_match_pattern(lawa, car_reg, fail_label, saved, allocated);
                // The car match is complete; reclaim its temporaries and
                // overwrite the source with the cdr so nested list patterns do
                // not grow the register file.
                self.next_reg = base;
                self.emit_cdr(value_reg, value_reg);
                self.compile_match_pattern(kucha, value_reg, fail_label, saved, allocated);
            }
        }
    }

    fn is_match_default_clause(clause: &Expr) -> bool {
        match clause {
            Expr::Atom(_) | Expr::Nil => true,
            Expr::Cons { lawa, .. } => lawa
                .get_atom()
                .map(|tok| matches!(tok.text.as_str(), "else" | "plata"))
                .unwrap_or(false),
        }
    }

    fn compile_match(&mut self, args: Rc<Expr>, is_tail: bool) -> u8 {
        if args.is_nil() {
            panic!("tigadala: expected a value expression");
        }
        let end_label = self.new_label();
        let result = self.alloc_temp();
        self.emit_mv(result, X0);
        let key_reg = self.compile_expr(args.lawa(), false);
        let clause_base = key_reg.saturating_add(1);

        let mut current = args.kucha();
        while !current.is_nil() {
            self.next_reg = clause_base;
            let clause = current.lawa();
            let remaining = current.kucha();

            if Self::is_match_default_clause(&clause) {
                let head = clause.lawa();
                let head_text = head.get_atom().map(|tok| tok.text.clone());
                let value = match head_text.as_deref() {
                    Some("else") => self.compile_progn(clause.kucha(), is_tail),
                    Some("plata") => self.compile_expr(clause.clone(), is_tail),
                    _ => self.compile_expr(clause.clone(), is_tail),
                };
                if value != result {
                    self.emit_mv(result, value);
                }
                self.emit_j(&end_label);
                break;
            }

            let pattern = clause.lawa();
            let body = clause.kucha();
            let fail_label = self.new_label();
            let mut saved = Vec::new();
            let mut allocated = Vec::new();
            self.compile_match_pattern(
                &pattern,
                key_reg,
                &fail_label,
                &mut saved,
                &mut allocated,
            );
            self.next_reg = result;
            let value = self.compile_progn(body, is_tail);
            for slot in &allocated {
                self.emit_dropcell(*slot);
            }
            if value != result {
                self.emit_mv(result, value);
            }
            self.emit_j(&end_label);

            self.emit_label(&fail_label);
            for slot in &allocated {
                self.emit_dropcell(*slot);
            }
            // Pattern bindings are clause-local for the compiler as well as
            // for the runtime cells dropped above.
            for (name, previous) in saved.into_iter().rev() {
                match previous {
                    Some(slot) => {
                        self.locals.insert(name, slot);
                    }
                    None => {
                        self.locals.remove(&name);
                    }
                }
            }
            current = remaining;
        }
        self.emit_label(&end_label);
        self.next_reg = result.saturating_add(1);
        result
    }

    fn compile_do(&mut self, args: Rc<Expr>, is_tail: bool) -> u8 {
        let bindings = args.lawa();
        let test_clause = args.kucha().lawa();
        let body_forms = args.kucha().kucha();
        let base = self.next_reg;
        let mut saved = Vec::new();
        let mut steps = Vec::new();
        let mut allocated = Vec::new();

        let mut current = bindings;
        while !current.is_nil() {
            let binding = current.lawa();
            let var_tok = binding
                .lawa()
                .get_atom()
                .expect("do: expected variable")
                .clone();
            let init = binding.kucha().lawa();
            let step = if binding.kucha().kucha().is_nil() {
                None
            } else {
                Some(binding.kucha().kucha().lawa())
            };
            let init_reg = self.compile_expr(init, false);
            let slot = self.alloc_local();
            self.emit_storecell(slot, init_reg);
            allocated.push(slot);
            let previous = self.locals.insert(var_tok.text.clone(), slot);
            saved.push((var_tok.text.clone(), previous));
            steps.push((slot, step));
            self.next_reg = base;
            current = current.kucha();
        }

        let start = self.new_label();
        let end = self.new_label();
        self.emit_label(&start);
        let test = self.compile_expr(test_clause.lawa(), false);
        self.emit_branch_if_true(test, &end);
        self.next_reg = base;

        let mut body = body_forms;
        while !body.is_nil() {
            let _ = self.compile_expr(body.lawa(), false);
            self.next_reg = base;
            body = body.kucha();
        }

        // Evaluate all step expressions before storing any of them, so steps
        // see the previous iteration's values (Common Lisp `do` semantics).
        let mut step_regs = Vec::new();
        for (slot, step) in &steps {
            if let Some(step) = step {
                step_regs.push((*slot, self.compile_expr(step.clone(), false)));
            }
        }
        for (slot, reg) in step_regs {
            self.emit_storecell(slot, reg);
        }
        self.next_reg = base;
        self.emit_j(&start);
        self.emit_label(&end);

        let result = if test_clause.kucha().is_nil() {
            let reg = self.alloc_temp();
            self.emit_mv(reg, X0);
            reg
        } else {
            self.compile_progn(test_clause.kucha(), is_tail)
        };
        for slot in allocated {
            self.emit_dropcell(slot);
        }

        for (name, previous) in saved.into_iter().rev() {
            match previous {
                Some(slot) => {
                    self.locals.insert(name, slot);
                }
                None => {
                    self.locals.remove(&name);
                }
            }
        }
        self.next_reg = result.saturating_add(1);
        result
    }

    fn compile_while(&mut self, args: Rc<Expr>) -> u8 {
        let test = args.lawa();
        let body = args.kucha().lawa();
        let start = self.new_label();
        let end = self.new_label();
        let base = self.next_reg;

        self.emit_label(&start);
        let cond = self.compile_expr(test, false);
        self.emit_branch_if_false(cond, &end);
        self.next_reg = base;
        let _ = self.compile_expr(body, false);
        self.next_reg = base;
        self.emit_j(&start);
        self.emit_label(&end);

        let result = self.alloc_temp();
        self.emit_mv(result, X0);
        self.next_reg = result.saturating_add(1);
        result
    }

    fn compile_cond(&mut self, args: Rc<Expr>, is_tail: bool) -> u8 {
        let mut current = args;
        let end_label = self.new_label();
        let result_reg = self.alloc_temp();
        self.emit_mv(result_reg, X0);
        let clause_base = self.next_reg;

        while !current.is_nil() {
            self.next_reg = clause_base;
            let clause = current.lawa();
            let remaining = current.kucha();
            let is_last_clause = remaining.is_nil();

            let value_clause =
                clause.is_atom() || (is_last_clause && Self::is_quote_form(&clause));
            if value_clause {
                self.next_reg = result_reg;
                let reg = self.compile_expr(clause, is_tail);
                if reg != result_reg {
                    self.emit_mv(result_reg, reg);
                }
                if is_tail && !self.is_toplevel {
                    let has_ret = self.func.bytecode.last()
                        .map(|i| {
                            let op = decode_op(*i);
                            op == OP_TAIL || op == OP_RET
                        })
                        .unwrap_or(false);
                    if !has_ret {
                        self.emit_ret(result_reg);
                    }
                }
                break;
            }

            let head_is_else = clause
                .lawa()
                .get_atom()
                .map(|tok| tok.text == "else")
                .unwrap_or(false);
            if head_is_else {
                self.next_reg = result_reg;
                let else_reg = self.compile_progn(clause.kucha(), is_tail);
                if else_reg != result_reg {
                    self.emit_mv(result_reg, else_reg);
                }
                if is_tail && !self.is_toplevel {
                    let has_ret = self.func.bytecode.last()
                        .map(|i| {
                            let op = decode_op(*i);
                            op == OP_TAIL || op == OP_RET
                        })
                        .unwrap_or(false);
                    if !has_ret {
                        self.emit_ret(result_reg);
                    }
                } else {
                    self.emit_j(&end_label);
                }
                break;
            }

            // A quoted clause that is not last behaves like the tree
            // interpreter: its `plata` test is false, so it is skipped.
            if Self::is_quote_form(&clause) {
                current = remaining;
                continue;
            }

            let test_expr = clause.lawa();
            let rest = clause.kucha();

            let test_reg = self.compile_expr(test_expr, false);
            let next_label = self.new_label();

            self.emit_branch_if_false(test_reg, &next_label);

            self.next_reg = result_reg;
            let then_reg = if rest.is_nil() {
                self.compile_expr(clause.clone(), is_tail)
            } else {
                self.compile_expr(rest.lawa(), is_tail)
            };
            if then_reg != result_reg {
                self.emit_mv(result_reg, then_reg);
            }

            if is_tail && !self.is_toplevel {
                let has_ret = self.func.bytecode.last()
                    .map(|i| {
                        let op = decode_op(*i);
                        op == OP_TAIL || op == OP_RET
                    })
                    .unwrap_or(false);
                if !has_ret {
                    self.emit_ret(result_reg);
                }
            } else {
                self.emit_j(&end_label);
            }

            self.emit_label(&next_label);

            // Match the tree interpreter: the final clause is an implicit
            // else. If its test fails, evaluate the whole clause instead of
            // falling through with nil.
            if is_last_clause {
                self.next_reg = clause_base;
                let fallback_reg = self.compile_expr(clause, is_tail);
                if fallback_reg != result_reg {
                    self.emit_mv(result_reg, fallback_reg);
                }
                if is_tail && !self.is_toplevel {
                    let has_ret = self.func.bytecode.last()
                        .map(|i| {
                            let op = decode_op(*i);
                            op == OP_TAIL || op == OP_RET
                        })
                        .unwrap_or(false);
                    if !has_ret {
                        self.emit_ret(result_reg);
                    }
                } else {
                    self.emit_j(&end_label);
                }
            }

            current = remaining;
        }

        if !(is_tail && !self.is_toplevel) {
            self.emit_label(&end_label);
        }

        result_reg
    }

    fn compile_setq(&mut self, args: Rc<Expr>, _is_tail: bool) -> u8 {
        let mut current = args;
        let mut result = X0;

        while !current.is_nil() {
            let var = current.lawa();
            current = current.kucha();
            if current.is_nil() {
                panic!("movo: odd number of args");
            }
            let val = self.compile_expr(current.lawa(), false);
            current = current.kucha();

            let var_tok = var.get_atom().expect("movo: no tiga param");
            if let Some(&slot) = self.locals.get(&var_tok.text) {
                self.emit_storecell(slot, val);
                result = val;
            } else if let Some(&idx) = self.upvalue_names.get(&var_tok.text) {
                self.emit_setupval(val, idx as u32);
                result = val;
            } else if let Some(idx) = self.resolve_upvalue(&var_tok.text) {
                self.emit_setupval(val, idx as u32);
                result = val;
            } else {
                if self.top_level_origin && self.current_module.is_some() {
                    self.module_defs.insert(var_tok.text.clone());
                }
                let global_name = if self.module_defs.contains(&var_tok.text)
                    || self.top_level_origin
                {
                    self.module_global_name(&var_tok.text)
                } else {
                    var_tok.text.clone()
                };
                let name_idx = self.add_const(Value::Symbol(global_name.into()));
                if self.top_level_origin {
                    self.emit_defglobal(val, name_idx as u32);
                } else {
                    self.emit_setglobal(val, name_idx as u32);
                }
                result = val;
            }
        }

        result
    }

    fn compile_progn(&mut self, args: Rc<Expr>, is_tail: bool) -> u8 {
        let mut result = X0;
        let mut current = args;
        let base = self.next_reg;
        while !current.is_nil() {
            let form = current.lawa();
            if let Some(head) = form.lawa().get_atom() {
                if head.text == "sada" {
                    let definitions = form.kucha().lawa();
                    let rest = current.kucha();
                    let body = if rest.is_nil() {
                        Rc::new(Expr::Nil)
                    } else {
                        upa(tiga_expr(make_tiga("in")), rest)
                    };
                    let letrec_args = upa(
                        definitions,
                        upa(body, Rc::new(Expr::Nil)),
                    );
                    result = self.compile_letrec(letrec_args, is_tail);
                    break;
                }
            }

            let is_last = current.kucha().is_nil();
            result = self.compile_expr(form, is_tail && is_last);
            if !is_last {
                // The intermediate value is discarded; reuse its temporaries
                // for the next form.
                self.next_reg = base;
            }
            current = current.kucha();
        }
        self.next_reg = result.saturating_add(1);
        result
    }

    fn builtin_index(name: &str) -> Option<u16> {
        match name {
            "celi" => Some(0),
            "lata" => Some(1),
            "kuzi" => Some(2),
            "gusha" => Some(3),
            "aba" => Some(4),
            "unta" => Some(5),
            "abashato" => Some(6),
            "untashato" => Some(7),
            "shato" => Some(8),
            "nyeshato" => Some(9),
            "lawa" => Some(10),
            "kucha" => Some(11),
            "upa" => Some(12),
            "mite" => Some(13),
            "mite_str" => Some(14),
            "beru" => Some(15),
            "sys_listen" => Some(16),
            "sys_accept" => Some(17),
            "sys_read" => Some(18),
            "sys_write" => Some(19),
            "sys_close" => Some(20),
            "sys_http_parse_path" => Some(21),
            "sys_http_ok" => Some(22),
            "sys_http_not_found" => Some(23),
            "sys_http_parse_request" => Some(24),
            "sys_http_response" => Some(25),
            "sys_url_decode" => Some(26),
            "sys_read_http" => Some(27),
            "sys_args" => Some(28),
            "sys_string_find" => Some(29),
            "sys_string_length" => Some(30),
            "sys_string_substr" => Some(31),
            "sys_string_concat" => Some(32),
            "sys_string_split" => Some(33),
            "sys_string_replace" => Some(34),
            "sys_string_trim" => Some(35),
            "mod" => Some(36),
            "abs" => Some(37),
            "max" => Some(38),
            "min" => Some(39),
            "floor" => Some(40),
            "ceiling" => Some(41),
            "truncate" => Some(42),
            "round" => Some(43),
            "expt" => Some(44),
            "sqrt" => Some(45),
            "random" => Some(46),
            "zerop" => Some(47),
            "plusp" => Some(48),
            "minusp" => Some(49),
            "evenp" => Some(50),
            "oddp" => Some(51),
            "numberp" => Some(52),
            "upasi" => Some(53),
            "unusi" => Some(54),
            "nyasi" => Some(55),
            "syscall" => Some(56),
            "sys_getpid" => Some(57),
            "sys_getppid" => Some(58),
            "sys_getuid" => Some(59),
            "sys_geteuid" => Some(60),
            "sys_getgid" => Some(61),
            "sys_getegid" => Some(62),
            "sys_kill" => Some(63),
            "sys_raise" => Some(64),
            "sys_exit" => Some(65),
            "sys_sigaction" => Some(66),
            "sys_read_file" => Some(67),
            "sys_file_exists" => Some(68),
            "sys_string_ends_with" => Some(69),
            "sys_log" => Some(70),
            "sys_peer_addr" => Some(71),
            "sys_time_clf" => Some(72),
            "sys_http_body_length" => Some(73),
            "sys_access_log" => Some(74),
            "logand" => Some(75),
            "logior" => Some(76),
            "logxor" => Some(77),
            "lognot" => Some(78),
            "ash" => Some(79),
            "string_length" => Some(80),
            "string_ref" => Some(81),
            "substring" => Some(82),
            "string=?" => Some(83),
            "string->symbol" => Some(84),
            "symbol->string" => Some(85),
            "number->string" => Some(86),
            "display" => Some(87),
            "write" => Some(88),
            "format" => Some(89),
            "vector" => Some(90),
            "make-vector" => Some(91),
            "vector?" => Some(92),
            "vector-length" => Some(93),
            "vector-ref" => Some(94),
            "vector-set!" => Some(95),
            "vector->list" => Some(96),
            "list->vector" => Some(97),
            "mitotiga" => Some(98),
            "mitotigasi" => Some(99),
            "mitotigamovo" => Some(100),
            "mitotigamito" => Some(101),
            "mitotigamitosi" => Some(102),
            "mitotigaika" => Some(103),
            "mitotigamani" => Some(104),
            "mitotigalawa" => Some(105),
            "mitotigakucha" => Some(106),
            "bytes" => Some(107),
            "make-bytes" => Some(108),
            "bytes?" => Some(109),
            "bytes-length" => Some(110),
            "bytes-ref" => Some(111),
            "bytes-set!" => Some(112),
            "bytes->list" => Some(113),
            "list->bytes" => Some(114),
            "make-struct" => Some(115),
            "struct?" => Some(116),
            "struct-name" => Some(117),
            "struct-length" => Some(118),
            "struct-ref" => Some(119),
            "struct-set!" => Some(120),
            "sys_write_file" => Some(121),
            "sys_append_file" => Some(122),
            "sys_delete_file" => Some(123),
            "sys_rename_file" => Some(124),
            "sys_mkdir" => Some(125),
            "sys_is_dir" => Some(126),
            "sys_file_size" => Some(127),
            "sys_list_dir" => Some(128),
            "sys_getenv" => Some(129),
            "sys_setenv" => Some(130),
            "sys_unsetenv" => Some(131),
            "sys_stdin_read_line" => Some(132),
            "sys_system" => Some(133),
            "sys_connect" => Some(134),
            "read" => Some(135),
            "open-output-string" => Some(136),
            "port?" => Some(137),
            "write-to" => Some(138),
            "display-to" => Some(139),
            "write-string" => Some(140),
            "get-output-string" => Some(141),
            "close-port" => Some(142),
            "function-doc" => Some(143),
            "error?" => Some(144),
            "error-kind" => Some(145),
            "error-message" => Some(146),
            "function?" => Some(147),
            "function-name" => Some(148),
            "function-arity" => Some(149),
            "open-input-string" => Some(150),
            "open-input-file" => Some(151),
            "open-output-file" => Some(152),
            "read-line" => Some(153),
            "read-char" => Some(154),
            "apply" => Some(155),
            "eval" => Some(156),
            "values" => Some(157),
            "sys_unix_time" => Some(158),
            "sys_unix_time_ms" => Some(159),
            "sys_sleep_ms" => Some(160),
            "sys_utc_time" => Some(161),
            "json-parse" => Some(162),
            "json-stringify" => Some(163),
            "regex-match?" => Some(164),
            "regex-find" => Some(165),
            "regex-replace" => Some(166),
            "regex-split" => Some(167),
            "pupu" => Some(168),
            "pupumani" => Some(169),
            "pupumovo" => Some(170),
            "pupueleka" => Some(171),
            "pupusada" => Some(172),
            "pupukuzi" => Some(173),
            "pupudomu" => Some(174),
            "kw-ref" => Some(175),
            "sys_set_nonblocking" => Some(176),
            "sys_wait_readable" => Some(177),
            "sys_read_http_timeout" => Some(178),
            "ratio" => Some(179),
            "rational?" => Some(180),
            "numerator" => Some(181),
            "denominator" => Some(182),
            "complex" => Some(183),
            "complex?" => Some(184),
            "real-part" => Some(185),
            "imag-part" => Some(186),
            "conjugate" => Some(187),
            "bigint" => Some(188),
            "bignum?" => Some(189),
            "string-upcase" => Some(190),
            "string-downcase" => Some(191),
            "string->list" => Some(192),
            "list->string" => Some(193),
            "string-append" => Some(194),
            "char?" => Some(195),
            "char->integer" => Some(196),
            "integer->char" => Some(197),
            "char-alphabetic?" => Some(198),
            "char-numeric?" => Some(199),
            "char-whitespace?" => Some(200),
            "char-upper-case?" => Some(201),
            "char-lower-case?" => Some(202),
            "char-upcase" => Some(203),
            "char-downcase" => Some(204),
            "vector-map" => Some(205),
            "vector-for-each" => Some(206),
            "vector-copy" => Some(207),
            "vector-fill!" => Some(208),
            "vector-append" => Some(209),
            "sys_spawn" => Some(210),
            "sys_waitpid" => Some(211),
            "sys_tls_listen" => Some(212),
            _ => None,
        }
    }

    fn spill_pending_args(&mut self, args: &mut [ArgLoc]) {
        for arg in args {
            if let ArgLoc::Reg(reg) = *arg {
                let slot = self.alloc_local();
                self.emit_storecell(slot, reg);
                *arg = ArgLoc::Cell(slot);
            }
        }
    }

    fn materialize_args(&mut self, args: &mut [ArgLoc]) {
        if args.iter().any(|arg| matches!(arg, ArgLoc::Cell(_))) {
            // Mixed register/cell arguments need a uniform source: loading a
            // cell into X10+ can otherwise overwrite a later register argument.
            self.spill_pending_args(args);
        }
        for (index, arg) in args.iter().enumerate() {
            let target = X10 + index as u8;
            match *arg {
                ArgLoc::Reg(reg) => {
                    if reg != target {
                        self.emit_mv(target, reg);
                    }
                }
                ArgLoc::Cell(slot) => self.emit_loadcell(target, slot as u32),
            }
        }
    }

    fn drop_spilled_args(&mut self, args: &[ArgLoc]) {
        for arg in args {
            if let ArgLoc::Cell(slot) = arg {
                self.emit_dropcell(*slot);
            }
        }
    }

    fn compile_muhemovo(&mut self, args: Rc<Expr>, is_tail: bool) -> u8 {
        if args.is_nil() {
            panic!("muhemovo: expected a target expression");
        }
        let target_expr = args.lawa();
        let call_args = args.kucha();

        let mut declared_argc = 0;
        let mut counter = call_args.clone();
        while !counter.is_nil() {
            declared_argc += 1;
            counter = counter.kucha();
        }
        assert!(
            declared_argc <= 54,
            "call: at most 54 arguments fit in the register file, got {}",
            declared_argc
        );

        let target_reg = self.compile_expr(target_expr, false);
        let args_base = self.next_reg;

        let mut argc = 0;
        let mut current = call_args;
        let mut arg_locs = Vec::new();
        while !current.is_nil() {
            let arg_reg = self.compile_expr(current.lawa(), false);
            arg_locs.push(ArgLoc::Reg(arg_reg));
            argc += 1;
            if self.next_reg >= SPILL_THRESHOLD {
                self.spill_pending_args(&mut arg_locs);
                self.next_reg = args_base;
            }
            current = current.kucha();
        }

        let call_reg = if target_reg >= X10 && target_reg < X10 + argc as u8 {
            for arg in &mut arg_locs {
                if let ArgLoc::Reg(X3) = *arg {
                    let scratch = self.alloc_temp();
                    self.emit_mv(scratch, X3);
                    *arg = ArgLoc::Reg(scratch);
                    break;
                }
            }
            self.emit_mv(X3, target_reg);
            X3
        } else if is_tail && !self.is_toplevel && target_reg < X8 {
            self.emit_mv(X9, target_reg);
            X9
        } else {
            target_reg
        };

        self.materialize_args(&mut arg_locs);

        let result_reg = self.alloc_temp();
        if is_tail && !self.is_toplevel {
            self.emit_tail(call_reg, argc as u8);
        } else {
            self.emit_call(result_reg, call_reg, argc as u8);
        }
        self.drop_spilled_args(&arg_locs);
        self.next_reg = result_reg.saturating_add(1);
        result_reg
    }

    fn compile_call(&mut self, name: &str, args: Rc<Expr>, is_tail: bool) -> u8 {
        let mut declared_argc = 0;
        let mut counter = args.clone();
        while !counter.is_nil() {
            declared_argc += 1;
            counter = counter.kucha();
        }
        assert!(
            declared_argc <= 54,
            "call: at most 54 arguments fit in the register file, got {}",
            declared_argc
        );

        let args_base = self.next_reg;
        let mut argc = 0;
        let mut current = args;
        let mut arg_locs = Vec::new();
        while !current.is_nil() {
            let arg_reg = self.compile_expr(current.lawa(), false);
            arg_locs.push(ArgLoc::Reg(arg_reg));
            argc += 1;
            if self.next_reg >= SPILL_THRESHOLD {
                self.spill_pending_args(&mut arg_locs);
                self.next_reg = args_base;
            }
            current = current.kucha();
        }

        let func_reg = if let Some(&slot) = self.locals.get(name) {
            let reg = self.alloc_temp();
            self.emit_loadcell(reg, slot as u32);
            reg
        } else if let Some(&idx) = self.upvalue_names.get(name) {
            let reg = self.alloc_temp();
            self.emit_getupval(reg, idx as u32);
            reg
        } else if let Some(idx) = self.resolve_upvalue(name) {
            let reg = self.alloc_temp();
            self.emit_getupval(reg, idx as u32);
            reg
        } else if self.module_defs.contains(name) {
            let reg = self.alloc_temp();
            let global_name = self.module_global_name(name);
            let idx = self.add_const(Value::Symbol(global_name.into()));
            self.emit_li(reg, idx as u32);
            reg
        } else if let Some(builtin_idx) = Self::builtin_index(name) {
            let reg = self.alloc_temp();
            let idx = self.add_const(Value::Builtin(builtin_idx));
            self.emit_li(reg, idx as u32);
            reg
        } else {
            let reg = self.alloc_temp();
            let idx = self.add_const(Value::Symbol(name.into()));
            self.emit_li(reg, idx as u32);
            reg
        };

        let call_reg = if func_reg >= X10 && func_reg < X10 + argc as u8 {
            // If any arg is in X3, move it out first since we'll clobber X3
            for arg in &mut arg_locs {
                if let ArgLoc::Reg(X3) = *arg {
                    let scratch = self.alloc_temp();
                    self.emit_mv(scratch, X3);
                    *arg = ArgLoc::Reg(scratch);
                    break;
                }
            }
            self.emit_mv(X3, func_reg);
            X3
        } else if is_tail && !self.is_toplevel && func_reg < X8 {
            // For tail calls, keep the callee out of the argument range.
            self.emit_mv(X9, func_reg);
            X9
        } else {
            func_reg
        };

        self.materialize_args(&mut arg_locs);

        // Arguments now live in X10+; only the result is live after the call.
        self.next_reg = args_base;
        let result_reg = self.alloc_temp();
        if is_tail && !self.is_toplevel {
            self.emit_tail(call_reg, argc as u8);
        } else {
            self.emit_call(result_reg, call_reg, argc as u8);
        }
        self.drop_spilled_args(&arg_locs);
        // Argument and callee temporaries are dead once the call returns;
        // only the result register stays live.
        self.next_reg = result_reg.saturating_add(1);
        result_reg
    }

    fn is_quote_form(expr: &Expr) -> bool {
        expr.lawa()
            .get_atom()
            .map(|tok| tok.text == "plata")
            .unwrap_or(false)
    }

    fn is_reserved_form(name: &str) -> bool {
        matches!(
            name,
            "plata"
                | "platashato"
                | "nyeplata"
                | "nyeplatatomo"
                | "ka"
                | "dala"
                | "zido"
                | "zidokuzi"
                | "in"
                | "movo"
                | "domusi"
                | "dalasi"
                | "tigadala"
                | "zidodomu"
                | "muhemovo"
                | "muhe"
                | "sama"
                | "sada"
                | "samasada"
                | "platasi"
                | "plataunta"
                | "upano"
                | "tigasada"
                | "movoin"
                | "valomovo"
        )
    }

    fn hygienize_macro_body(expr: Rc<Expr>, counter: &mut u64) -> Rc<Expr> {
        if let Expr::Cons { lawa, kucha } = expr.as_ref() {
            if let Some(head) = lawa.get_atom() {
                if head.text == "platashato" {
                    let template = kucha.lawa();
                    let renamed = Self::hygienize_template(
                        template,
                        &mut HashMap::new(),
                        counter,
                    );
                    return upa(head_expr(&head), upa(renamed, Rc::new(Expr::Nil)));
                }
                if matches!(head.text.as_str(), "plata" | "nyeplata" | "nyeplatatomo") {
                    return expr;
                }
            }
            let new_lawa = Self::hygienize_macro_body(lawa.clone(), counter);
            let new_kucha = Self::map_hygiene_list(
                kucha.clone(),
                &mut |item| Self::hygienize_macro_body(item, counter),
            );
            return upa(new_lawa, new_kucha);
        }
        expr
    }

    fn map_hygiene_list(
        list: Rc<Expr>,
        f: &mut impl FnMut(Rc<Expr>) -> Rc<Expr>,
    ) -> Rc<Expr> {
        match list.as_ref() {
            Expr::Nil => Rc::new(Expr::Nil),
            Expr::Cons { lawa, kucha } => {
                let new_lawa = f(lawa.clone());
                let new_kucha = Self::map_hygiene_list(kucha.clone(), f);
                upa(new_lawa, new_kucha)
            }
            other => f(Rc::new(other.clone())),
        }
    }

    fn hygienize_template(
        expr: Rc<Expr>,
        env: &mut HashMap<String, String>,
        counter: &mut u64,
    ) -> Rc<Expr> {
        match expr.as_ref() {
            Expr::Nil => Rc::new(Expr::Nil),
            Expr::Atom(token) => {
                if token.typ == TokenType::Tiga {
                    if let Some(name) = env.get(&token.text) {
                        return Rc::new(Expr::Atom(Rc::new(renamed_token(token, name))));
                    }
                }
                expr
            }
            Expr::Cons { lawa, kucha } => {
                let head = lawa.get_atom().map(|token| token.text.clone());
                match head.as_deref() {
                    Some("plata") | Some("nyeplata") | Some("nyeplatatomo") => expr,
                    Some("platashato") => {
                        let template = Self::hygienize_template(kucha.lawa(), env, counter);
                        upa(lawa.clone(), upa(template, Rc::new(Expr::Nil)))
                    }
                    Some("muhe") => Self::hygienize_muhe(expr.clone(), env, counter),
                    Some("zido") => Self::hygienize_zido(expr.clone(), env, counter),
                    Some("zidokuzi") => Self::hygienize_letrec(expr.clone(), env, counter),
                    Some("zidodomu") => Self::hygienize_do(expr.clone(), env, counter),
                    Some("tigadala") => Self::hygienize_match(expr.clone(), env, counter),
                    Some("sada") => Self::hygienize_sada(expr.clone(), env, counter),
                    Some("movo") => {
                        let args = Self::hygienize_list(kucha.clone(), env, counter);
                        upa(lawa.clone(), args)
                    }
                    _ => {
                        let new_head = Self::hygienize_template(lawa.clone(), env, counter);
                        let args = Self::hygienize_list(kucha.clone(), env, counter);
                        upa(new_head, args)
                    }
                }
            }
        }
    }

    fn hygienize_list(
        list: Rc<Expr>,
        env: &mut HashMap<String, String>,
        counter: &mut u64,
    ) -> Rc<Expr> {
        match list.as_ref() {
            Expr::Nil => Rc::new(Expr::Nil),
            Expr::Cons { lawa, kucha } => {
                if let Expr::Cons { lawa: inner, .. } = lawa.as_ref() {
                    if inner
                        .get_atom()
                        .map(|token| is_unquote_marker(&token.text))
                        .unwrap_or(false)
                    {
                        let new_kucha = Self::hygienize_list(kucha.clone(), env, counter);
                        return upa(lawa.clone(), new_kucha);
                    }
                }
                let new_lawa = Self::hygienize_template(lawa.clone(), env, counter);
                let new_kucha = Self::hygienize_list(kucha.clone(), env, counter);
                upa(new_lawa, new_kucha)
            }
            Expr::Atom(token) if token.typ == TokenType::Tiga => {
                if let Some(name) = env.get(&token.text) {
                    Rc::new(Expr::Atom(Rc::new(renamed_token(token, name))))
                } else {
                    list
                }
            }
            _ => list,
        }
    }

    fn hygienize_muhe(
        expr: Rc<Expr>,
        env: &mut HashMap<String, String>,
        counter: &mut u64,
    ) -> Rc<Expr> {
        let args = expr.kucha();
        let formals = args.lawa();
        let body = args.kucha();
        let mut body_env = env.clone();
        let new_formals = Self::hygienize_formals(formals, &mut body_env, counter);
        let new_body = Self::map_hygiene_list(body, &mut |item| {
            Self::hygienize_template(item, &mut body_env, counter)
        });
        upa(expr.lawa(), upa(new_formals, new_body))
    }

    fn hygienize_formals(
        formals: Rc<Expr>,
        env: &mut HashMap<String, String>,
        counter: &mut u64,
    ) -> Rc<Expr> {
        if let Expr::Atom(token) = formals.as_ref() {
            if token.typ == TokenType::Tiga {
                let name = fresh_hygiene_name(&token.text, counter);
                env.insert(token.text.clone(), name.clone());
                return Rc::new(Expr::Atom(Rc::new(renamed_token(token, &name))));
            }
            return formals;
        }
        let Expr::Cons { .. } = formals.as_ref() else {
            return formals;
        };
        // Formals may contain unquoted macro syntax; leave the whole list alone.
        let mut current = formals.clone();
        loop {
            match current.as_ref() {
                Expr::Nil => break,
                Expr::Cons { lawa, kucha } => {
                    let Some(token) = lawa.get_atom() else {
                        return formals;
                    };
                    if is_unquote_marker(&token.text) {
                        return formals;
                    }
                    current = kucha.clone();
                }
                Expr::Atom(token) if token.typ == TokenType::Tiga => {
                    if is_unquote_marker(&token.text) {
                        return formals;
                    }
                    break;
                }
                _ => return formals,
            }
        }

        let mut new_items = Vec::new();
        let mut current = formals.clone();
        let mut keyword_mode = false;
        let mut dotted_tail = None;
        loop {
            match current.as_ref() {
                Expr::Nil => break,
                Expr::Cons { lawa, kucha } => {
                    let token = lawa.get_atom().expect("formals checked");
                    if token.typ != TokenType::Tiga {
                        return formals;
                    }
                    if is_unquote_marker(&token.text) {
                        return formals;
                    }
                    if token.text == "&sama" {
                        keyword_mode = true;
                        new_items.push(Rc::new(Expr::Atom(token.clone())));
                    } else if token.text == "&kucha" || token.text == "&tiga" {
                        new_items.push(Rc::new(Expr::Atom(token.clone())));
                    } else if token.text.starts_with('&') {
                        new_items.push(Rc::new(Expr::Atom(token.clone())));
                    } else if keyword_mode {
                        let name = fresh_hygiene_name(&token.text, counter);
                        env.insert(token.text.clone(), name.clone());
                        env.insert(format!("&{}", token.text), format!("&{}", name));
                        new_items.push(Rc::new(Expr::Atom(Rc::new(renamed_token(&token, &name)))));
                    } else {
                        let name = fresh_hygiene_name(&token.text, counter);
                        env.insert(token.text.clone(), name.clone());
                        new_items.push(Rc::new(Expr::Atom(Rc::new(renamed_token(&token, &name)))));
                    }
                    current = kucha.clone();
                }
                Expr::Atom(token) => {
                    if token.typ == TokenType::Tiga && !keyword_mode {
                        let name = fresh_hygiene_name(&token.text, counter);
                        env.insert(token.text.clone(), name.clone());
                        dotted_tail =
                            Some(Rc::new(Expr::Atom(Rc::new(renamed_token(token, &name)))));
                    } else {
                        dotted_tail = Some(Rc::new(Expr::Atom(token.clone())));
                    }
                    break;
                }
            }
        }
        let mut result = dotted_tail.unwrap_or_else(|| Rc::new(Expr::Nil));
        for item in new_items.into_iter().rev() {
            result = upa(item, result);
        }
        result
    }

    fn hygienize_zido(
        expr: Rc<Expr>,
        env: &mut HashMap<String, String>,
        counter: &mut u64,
    ) -> Rc<Expr> {
        let args = expr.kucha();
        let first = args.lawa();
        if let Some(name) = first.get_atom().filter(|token| token.typ == TokenType::Tiga) {
            let mut init_env = env.clone();
            let mut body_env = env.clone();
            let fresh = fresh_hygiene_name(&name.text, counter);
            body_env.insert(name.text.clone(), fresh.clone());
            let renamed_name = Rc::new(Expr::Atom(Rc::new(renamed_token(&name, &fresh))));
            let rest = args.kucha();
            let bindings = rest.lawa();
            let body = rest.kucha();
            let new_bindings =
                Self::hygienize_bindings(bindings, &mut init_env, &mut body_env, counter);
            let new_body = Self::map_hygiene_list(body, &mut |item| {
                Self::hygienize_template(item, &mut body_env, counter)
            });
            return upa(expr.lawa(), upa(renamed_name, upa(new_bindings, new_body)));
        }
        let body = args.kucha().lawa();
        let mut init_env = env.clone();
        let mut body_env = env.clone();
        let new_bindings =
            Self::hygienize_bindings(first, &mut init_env, &mut body_env, counter);
        let new_body = Self::hygienize_template(body, &mut body_env, counter);
        upa(expr.lawa(), upa(new_bindings, upa(new_body, Rc::new(Expr::Nil))))
    }

    fn hygienize_bindings(
        bindings: Rc<Expr>,
        init_env: &mut HashMap<String, String>,
        body_env: &mut HashMap<String, String>,
        counter: &mut u64,
    ) -> Rc<Expr> {
        let mut result = Vec::new();
        let mut current = bindings.clone();
        loop {
            match current.as_ref() {
                Expr::Nil => break,
                Expr::Cons { lawa, kucha } => {
                    let binding = lawa.clone();
                    if is_unquote_form(&binding) {
                        result.push(binding);
                        current = kucha.clone();
                        continue;
                    }
                    let pattern = binding.lawa();
                    let init = binding.kucha().lawa();
                    let new_init = Self::hygienize_template(init, init_env, counter);
                    let new_pattern = Self::hygienize_binding_pattern(pattern, body_env, counter);
                    result.push(upa(new_pattern, upa(new_init, Rc::new(Expr::Nil))));
                    current = kucha.clone();
                }
                _ => return bindings,
            }
        }
        let mut out = Rc::new(Expr::Nil);
        for item in result.into_iter().rev() {
            out = upa(item, out);
        }
        out
    }

    fn hygienize_binding_pattern(
        pattern: Rc<Expr>,
        env: &mut HashMap<String, String>,
        counter: &mut u64,
    ) -> Rc<Expr> {
        match pattern.as_ref() {
            Expr::Nil => pattern,
            Expr::Atom(token) if token.typ == TokenType::Tiga => {
                let name = fresh_hygiene_name(&token.text, counter);
                env.insert(token.text.clone(), name.clone());
                Rc::new(Expr::Atom(Rc::new(renamed_token(token, &name))))
            }
            Expr::Cons { lawa, kucha } => {
                let head_name = lawa.get_atom().map(|token| token.text.clone());
                if matches!(
                    head_name.as_deref(),
                    Some("plata") | Some("nyeplata") | Some("nyeplatatomo")
                ) {
                    return pattern;
                }
                let new_lawa = Self::hygienize_binding_pattern(lawa.clone(), env, counter);
                let new_kucha = Self::hygienize_binding_pattern(kucha.clone(), env, counter);
                upa(new_lawa, new_kucha)
            }
            _ => pattern,
        }
    }

    fn hygienize_letrec(
        expr: Rc<Expr>,
        env: &mut HashMap<String, String>,
        counter: &mut u64,
    ) -> Rc<Expr> {
        let args = expr.kucha();
        let bindings = args.lawa();
        let body = args.kucha().lawa();
        let mut body_env = env.clone();
        let mut names = Vec::new();
        let mut current = bindings.clone();
        loop {
            match current.as_ref() {
                Expr::Nil => break,
                Expr::Cons { lawa, kucha } => {
                    if is_unquote_form(lawa) {
                        return expr;
                    }
                    if let Some(name) = lawa.lawa().get_atom() {
                        let fresh = fresh_hygiene_name(&name.text, counter);
                        body_env.insert(name.text.clone(), fresh.clone());
                        names.push((name.text.clone(), fresh));
                    } else {
                        return expr;
                    }
                    current = kucha.clone();
                }
                _ => return expr,
            }
        }
        let mut result = Vec::new();
        let mut current = bindings;
        let mut index = 0usize;
        loop {
            match current.as_ref() {
                Expr::Nil => break,
                Expr::Cons { lawa, kucha } => {
                    let pattern = Rc::new(Expr::Atom(Rc::new(renamed_token(
                        &lawa.lawa().get_atom().expect("checked"),
                        &names[index].1,
                    ))));
                    let init = Self::hygienize_template(lawa.kucha().lawa(), &mut body_env, counter);
                    result.push(upa(pattern, upa(init, Rc::new(Expr::Nil))));
                    index += 1;
                    current = kucha.clone();
                }
                _ => return expr,
            }
        }
        let mut new_bindings = Rc::new(Expr::Nil);
        for item in result.into_iter().rev() {
            new_bindings = upa(item, new_bindings);
        }
        let new_body = Self::hygienize_template(body, &mut body_env, counter);
        upa(expr.lawa(), upa(new_bindings, upa(new_body, Rc::new(Expr::Nil))))
    }

    fn hygienize_do(
        expr: Rc<Expr>,
        env: &mut HashMap<String, String>,
        counter: &mut u64,
    ) -> Rc<Expr> {
        let args = expr.kucha();
        let bindings = args.lawa();
        let mut body_env = env.clone();
        let mut new_bindings = Vec::new();
        let mut current = bindings;
        loop {
            match current.as_ref() {
                Expr::Nil => break,
                Expr::Cons { lawa, kucha } => {
                    if is_unquote_form(lawa) {
                        new_bindings.push(lawa.clone());
                        current = kucha.clone();
                        continue;
                    }
                    let name = match lawa.lawa().get_atom() {
                        Some(token) if token.typ == TokenType::Tiga => token,
                        _ => return expr,
                    };
                    let fresh = fresh_hygiene_name(&name.text, counter);
                    body_env.insert(name.text.clone(), fresh.clone());
                    let mut init_env = env.clone();
                    let init = Self::hygienize_template(lawa.kucha().lawa(), &mut init_env, counter);
                    let step = lawa.kucha().kucha();
                    let step = if step.is_nil() {
                        Rc::new(Expr::Nil)
                    } else {
                        Self::hygienize_template(step.lawa(), &mut body_env, counter)
                    };
                    let renamed = Rc::new(Expr::Atom(Rc::new(renamed_token(&name, &fresh))));
                    let binding = upa(renamed, upa(init, upa(step, Rc::new(Expr::Nil))));
                    new_bindings.push(binding);
                    current = kucha.clone();
                }
                _ => return expr,
            }
        }
        let mut bindings_out = Rc::new(Expr::Nil);
        for item in new_bindings.into_iter().rev() {
            bindings_out = upa(item, bindings_out);
        }
        let test = Self::hygienize_template(args.kucha().lawa(), &mut body_env, counter);
        let body = Self::map_hygiene_list(args.kucha().kucha(), &mut |item| {
            Self::hygienize_template(item, &mut body_env, counter)
        });
        upa(expr.lawa(), upa(bindings_out, upa(test, body)))
    }

    fn hygienize_match(
        expr: Rc<Expr>,
        env: &mut HashMap<String, String>,
        counter: &mut u64,
    ) -> Rc<Expr> {
        let args = expr.kucha();
        let key = Self::hygienize_template(args.lawa(), env, counter);
        let mut clauses = Vec::new();
        let mut current = args.kucha();
        loop {
            match current.as_ref() {
                Expr::Nil => break,
                Expr::Cons { lawa, kucha } => {
                    let clause = lawa.clone();
                    if is_unquote_form(&clause) {
                        clauses.push(clause);
                        current = kucha.clone();
                        continue;
                    }
                    let head = clause.lawa();
                    let head_name = head.get_atom().map(|token| token.text.clone());
                    let is_default = clause.is_atom()
                        || matches!(head_name.as_deref(), Some("else") | Some("plata"));
                    let mut clause_env = env.clone();
                    let (new_pattern, new_body) = if is_default {
                        (head.clone(), clause.kucha())
                    } else {
                        let pattern = Self::hygienize_pattern(head.clone(), &mut clause_env, counter);
                        (pattern, clause.kucha())
                    };
                    let new_body = Self::map_hygiene_list(new_body, &mut |item| {
                        Self::hygienize_template(item, &mut clause_env, counter)
                    });
                    clauses.push(upa(new_pattern, new_body));
                    current = kucha.clone();
                }
                _ => return expr,
            }
        }
        let mut clauses_out = Rc::new(Expr::Nil);
        for item in clauses.into_iter().rev() {
            clauses_out = upa(item, clauses_out);
        }
        upa(expr.lawa(), upa(key, clauses_out))
    }

    fn hygienize_pattern(
        pattern: Rc<Expr>,
        env: &mut HashMap<String, String>,
        counter: &mut u64,
    ) -> Rc<Expr> {
        match pattern.as_ref() {
            Expr::Nil => pattern,
            Expr::Atom(token) if token.typ == TokenType::Tiga => {
                if token.text == "_" || Self::is_literal_match_symbol(&token.text) {
                    return pattern;
                }
                let name = fresh_hygiene_name(&token.text, counter);
                env.insert(token.text.clone(), name.clone());
                Rc::new(Expr::Atom(Rc::new(renamed_token(token, &name))))
            }
            Expr::Cons { lawa, kucha } => {
                let head = lawa.get_atom().map(|token| token.text.clone());
                if matches!(
                    head.as_deref(),
                    Some("plata") | Some("nyeplata") | Some("nyeplatatomo")
                ) {
                    return pattern;
                }
                if head.as_deref() == Some("?") {
                    let name = kucha.lawa();
                    let name = match name.get_atom() {
                        Some(token) if token.typ == TokenType::Tiga => token,
                        _ => return pattern,
                    };
                    let fresh = fresh_hygiene_name(&name.text, counter);
                    env.insert(name.text.clone(), fresh.clone());
                    let renamed = Rc::new(Expr::Atom(Rc::new(renamed_token(&name, &fresh))));
                    let sub = kucha.kucha();
                    let new_sub = if sub.is_nil() {
                        Rc::new(Expr::Nil)
                    } else {
                        Self::hygienize_pattern(sub.lawa(), env, counter)
                    };
                    let tail = if new_sub.is_nil() {
                        Rc::new(Expr::Nil)
                    } else {
                        upa(new_sub, Rc::new(Expr::Nil))
                    };
                    return upa(lawa.clone(), upa(renamed, tail));
                }
                let new_lawa = Self::hygienize_pattern(lawa.clone(), env, counter);
                let new_kucha = Self::hygienize_pattern(kucha.clone(), env, counter);
                upa(new_lawa, new_kucha)
            }
            _ => pattern,
        }
    }

    fn hygienize_sada(
        expr: Rc<Expr>,
        env: &mut HashMap<String, String>,
        counter: &mut u64,
    ) -> Rc<Expr> {
        let definitions = expr.kucha().lawa();
        let mut body_env = env.clone();
        let mut names = Vec::new();
        let mut current = definitions.clone();
        loop {
            match current.as_ref() {
                Expr::Nil => break,
                Expr::Cons { lawa, kucha } => {
                    if is_unquote_form(lawa) {
                        return expr;
                    }
                    if let Some(name) = lawa.lawa().get_atom() {
                        let fresh = fresh_hygiene_name(&name.text, counter);
                        body_env.insert(name.text.clone(), fresh.clone());
                        names.push(fresh);
                    } else {
                        return expr;
                    }
                    current = kucha.clone();
                }
                _ => return expr,
            }
        }
        let mut result = Vec::new();
        let mut current = definitions;
        let mut index = 0usize;
        loop {
            match current.as_ref() {
                Expr::Nil => break,
                Expr::Cons { lawa, kucha } => {
                    let name = lawa.lawa().get_atom().expect("checked");
                    let renamed = Rc::new(Expr::Atom(Rc::new(renamed_token(&name, &names[index]))));
                    let lambda = lawa.kucha().lawa();
                    let lambda = Self::hygienize_muhe(lambda, &mut body_env, counter);
                    result.push(upa(renamed, upa(lambda, Rc::new(Expr::Nil))));
                    index += 1;
                    current = kucha.clone();
                }
                _ => return expr,
            }
        }
        let mut out = Rc::new(Expr::Nil);
        for item in result.into_iter().rev() {
            out = upa(item, out);
        }
        upa(expr.lawa(), upa(out, Rc::new(Expr::Nil)))
    }

    fn define_macro(&mut self, spec: Rc<Expr>) {
        let parts = type_hint::proper_list(spec.as_ref())
            .unwrap_or_else(|| panic!("defmacro: expected (name formals body...)"));
        if parts.len() < 3 {
            panic!("defmacro: expected name, formals, and body");
        }
        let name_tok = parts[0]
            .get_atom()
            .expect("defmacro: expected macro name");
        if name_tok.typ != TokenType::Tiga {
            panic!("defmacro: macro name must be a symbol");
        }
        let short_name = name_tok.text.clone();
        if Self::is_reserved_form(&short_name) {
            panic!("samasada: cannot redefine special form {}", short_name);
        }
        let name = self.module_global_name(&short_name);
        let formals = parts[1].clone();
        let body = if parts.len() == 3 {
            parts[2].clone()
        } else {
            let mut seq = Rc::new(Expr::Nil);
            for body in parts[2..].iter().rev() {
                seq = upa(body.clone(), seq);
            }
            upa(tiga_expr(make_tiga("in")), seq)
        };
        let mut counter = self.macros.borrow().hygiene_counter;
        let body = Self::hygienize_macro_body(body, &mut counter);
        self.macros.borrow_mut().hygiene_counter = counter;
        let lambda = upa(
            tiga_expr(make_tiga("muhe")),
            upa(formals, upa(body, Rc::new(Expr::Nil))),
        );
        self.macros.borrow_mut().defs.insert(name, lambda);
    }

    fn macro_head(&self, expr: &Rc<Expr>) -> Option<String> {
        let Expr::Cons { lawa, .. } = expr.as_ref() else {
            return None;
        };
        let tok = lawa.get_atom()?;
        if tok.typ != TokenType::Tiga {
            return None;
        }
        if Self::is_reserved_form(&tok.text) {
            return None;
        }
        let short = tok.text.clone();
        let env = self.macros.borrow();
        if self.current_module.is_some() {
            let qualified = self.module_global_name(&short);
            if env.defs.contains_key(&qualified) {
                return Some(qualified);
            }
        }
        if env.defs.contains_key(&short) {
            Some(short)
        } else {
            None
        }
    }

    fn expand_macro(&mut self, name: &str, args: Rc<Expr>) -> Rc<Expr> {
        let lambda = {
            let env = self.macros.borrow();
            env.defs.get(name).cloned()
        }
        .unwrap_or_else(|| panic!("undefined macro: {}", name));
        let mut env = self.macros.borrow_mut();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            env.ctx.apply(name, lambda, args)
        }));
        match result {
            Ok(value) => {
                env.ctx.reset_transient();
                value
            }
            Err(payload) => {
                env.ctx.reset_transient();
                std::panic::resume_unwind(payload)
            }
        }
    }

    fn ensure_upvalue(&mut self, name: &str, source: UpvalueSource) -> u16 {
        if let Some(&idx) = self.upvalue_names.get(name) {
            return idx;
        }
        let idx = self.upvalues.len() as u16;
        let desc = match source {
            UpvalueSource::Local(slot) => UpvalueDesc::Local(slot),
            UpvalueSource::Upvalue(up) => UpvalueDesc::Upvalue(up),
        };
        self.upvalues.push(desc);
        self.upvalue_names.insert(name.to_string(), idx);
        idx
    }

    fn resolve_upvalue(&mut self, name: &str) -> Option<u16> {
        let source = self.capture_env.as_ref()?.bindings.get(name).copied()?;
        Some(self.ensure_upvalue(name, source))
    }


    pub(crate) fn predefined_value(name: &str) -> Option<Value> {
        match name {
            "da" => Some(Value::Bool(true)),
            "nye" => Some(Value::Bool(false)),
            "nya" => Some(Value::Nil),
            "nil" => Some(Value::Nil),
            "unu" => Some(Value::Number(1)),
            "du" => Some(Value::Number(2)),
            "unudu" => Some(Value::Number(3)),
            "dudu" => Some(Value::Number(4)),
            "mani" => Some(Value::Number(5)),
            _ => None,
        }
    }

    fn expr_to_value(expr: &Expr) -> Value {
        match expr {
            Expr::Nil => Value::Nil,
            Expr::Atom(tok) => {
                match tok.typ {
                    crate::token::TokenType::Number => Value::Number(tok.num),
                    crate::token::TokenType::Float => Value::Float(tok.float),
                    crate::token::TokenType::Char => Value::Char(tok.ch),
                    crate::token::TokenType::String => Value::String(tok.text.clone().into()),
                    _ => {
                        Self::predefined_value(&tok.text)
                            .unwrap_or_else(|| Value::Symbol(tok.text.clone().into()))
                    }
                }
            }
            Expr::Cons { lawa, kucha } => {
                let car = Self::expr_to_value(lawa);
                let cdr = Self::expr_to_value(kucha);
                Value::Cons(Rc::new((car, cdr)))
            }
        }
    }

    fn alloc_reg(&mut self) -> u8 {
        assert!(
            self.next_reg < 64,
            "compiler: out of registers in {} (64 available); simplify the expression",
            self.func.name
        );
        let reg = self.next_reg;
        self.next_reg += 1;
        if self.next_reg > self.func.used_regs {
            self.func.used_regs = self.next_reg;
        }
        reg
    }

    fn alloc_temp(&mut self) -> u8 {
        self.alloc_reg()
    }

    fn alloc_local(&mut self) -> u16 {
        let slot = self.next_cell;
        self.next_cell += 1;
        slot
    }

    fn add_const(&mut self, val: Value) -> usize {
        let idx = self.func.const_pool.len();
        self.func.const_pool.push(val);
        idx
    }

    fn new_label(&mut self) -> String {
        let label = format!("L{}", self.label_counter);
        self.label_counter += 1;
        label
    }

    fn emit_label(&mut self, label: &str) {
        self.labels.insert(label.to_string(), self.func.bytecode.len());
    }

    fn push_inst(&mut self, inst: Inst) {
        self.func.bytecode.push(inst);
        self.func.spans.push(self.current_span);
        self.func.files.push(self.current_file.clone());
    }

    fn emit_mv(&mut self, rd: u8, rs1: u8) {
        self.push_inst(encode_r(OP_MV, rd, rs1, X0, 0));
    }

    fn emit_li(&mut self, rd: u8, idx: u32) {
        self.push_inst(encode_u(OP_LI, rd, idx));
    }

    fn emit_loadcell(&mut self, rd: u8, slot: u32) {
        self.push_inst(encode_u(OP_LOADCELL, rd, slot));
    }

    fn emit_storecell(&mut self, slot: u16, value: u8) {
        self.push_inst(encode_u(OP_STORECELL, value, slot as u32));
    }

    fn emit_make_closure(&mut self, rd: u8, idx: u32) {
        self.push_inst(encode_u(OP_MAKE_CLOSURE, rd, idx));
    }

    fn emit_getupval(&mut self, rd: u8, idx: u32) {
        self.push_inst(encode_u(OP_GETUPVAL, rd, idx));
    }

    fn emit_setupval(&mut self, value: u8, idx: u32) {
        self.push_inst(encode_u(OP_SETUPVAL, value, idx));
    }

    fn emit_raise(&mut self, rs1: u8) {
        self.push_inst(encode_r(OP_RAISE, X0, rs1, X0, 0));
    }

    fn emit_guard(&mut self, rd: u8, handler: u8, body: u8) {
        self.push_inst(encode_r(OP_GUARD, rd, handler, body, 0));
    }

    fn emit_unwind_protect(&mut self, rd: u8, body: u8, cleanup: u8) {
        self.push_inst(encode_r(OP_UNWIND_PROTECT, rd, body, cleanup, 0));
    }

    fn emit_getglobal(&mut self, rd: u8, name_idx: u32) {
        self.push_inst(encode_u(OP_GETGLOBAL, rd, name_idx));
    }

    fn emit_defglobal(&mut self, rd: u8, name_idx: u32) {
        self.push_inst(encode_u(OP_DEFGLOBAL, rd, name_idx));
    }

    fn emit_setglobal(&mut self, rd: u8, name_idx: u32) {
        self.push_inst(encode_u(OP_SETGLOBAL, rd, name_idx));
    }

    fn emit_ret(&mut self, rs1: u8) {
        self.push_inst(encode_r(OP_RET, X0, rs1, X0, 0));
    }

    fn emit_call(&mut self, rd: u8, rs1: u8, argc: u8) {
        self.push_inst(encode_r(OP_CALL, rd, rs1, X0, argc));
    }

    fn emit_tail(&mut self, rs1: u8, argc: u8) {
        self.push_inst(encode_r(OP_TAIL, X0, rs1, X0, argc));
    }

    fn emit_branch_if_false(&mut self, reg: u8, label: &str) {
        // MITA truthiness matches the tree interpreter: only `da` is true.
        let true_reg = self.alloc_temp();
        let idx = self.add_const(Value::Bool(true));
        self.emit_li(true_reg, idx as u32);
        self.emit_bne(reg, true_reg, label);
    }

    fn emit_car(&mut self, rd: u8, rs1: u8) {
        self.push_inst(encode_r(OP_CAR, rd, rs1, X0, 0));
    }

    fn emit_dropcell(&mut self, slot: u16) {
        self.push_inst(encode_u(OP_DROPCELL, X0, slot as u32));
    }

    fn emit_cdr(&mut self, rd: u8, rs1: u8) {
        self.push_inst(encode_r(OP_CDR, rd, rs1, X0, 0));
    }

    fn emit_seq(&mut self, rd: u8, rs1: u8, rs2: u8) {
        self.push_inst(encode_r(OP_SEQ, rd, rs1, rs2, 0));
    }

    fn emit_branch_if_true(&mut self, reg: u8, label: &str) {
        let false_reg = self.alloc_temp();
        let idx = self.add_const(Value::Bool(false));
        self.emit_li(false_reg, idx as u32);
        self.emit_bne(reg, false_reg, label);
    }

    fn emit_bne(&mut self, rs1: u8, rs2: u8, label: &str) {
        let pc = self.func.bytecode.len();
        self.push_inst(encode_b(OP_BNE, rs1, rs2, 0));
        self.pending_jumps.push((pc, label.to_string()));
    }

    fn emit_j(&mut self, label: &str) {
        let pc = self.func.bytecode.len();
        self.push_inst(encode_j(OP_J, X0, 0));
        self.pending_jumps.push((pc, label.to_string()));
    }

    fn resolve_labels(&mut self) {
        for (pc, label) in &self.pending_jumps {
            let target = *self.labels.get(label).expect("undefined label") as i64;
            let offset = target - (*pc as i64 + 1);
            let inst = self.func.bytecode[*pc];
            let op = decode_op(inst);
            let resolved = match op {
                OP_BEQ | OP_BNE | OP_BLT | OP_BGE => {
                    let rs1 = decode_b_rs1(inst);
                    let rs2 = decode_b_rs2(inst);
                    encode_b(op, rs1, rs2, offset as i16)
                }
                OP_JAL | OP_J => {
                    let rd = decode_rd(inst);
                    encode_j(op, rd, offset as i32)
                }
                _ => panic!("unknown jump instruction"),
            };
            self.func.bytecode[*pc] = resolved;
        }
    }
}
