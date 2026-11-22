use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use crate::token::{Token, TokenType, make_token, make_tiga};
use crate::expr::{Expr, upa, tiga_expr};
use crate::elementary::{eval_init, lookup_elementary, Error};
use crate::parser::Parser;
use crate::type_hint;

fn errorf(msg: &str, arg: &str) -> ! {
    std::panic::panic_any(Error(format!("{} {}", msg, arg)));
}

pub struct Scope {
    pub vars: HashMap<String, Rc<Expr>>,
    pub fn_name: String,
    pub args: Rc<Expr>,
}

pub struct Context {
    pub scope: Vec<Scope>,
    pub stack_depth: usize,
    pub max_stack_depth: usize,
    tail_expr: Option<Rc<Expr>>,
    in_tail_position: bool,
    import_cache: HashSet<String>,
}

const TOP: &str = "<top>";

impl Context {
    pub fn new(depth: usize) -> Self {
        eval_init();
        let mut c = Context {
            scope: Vec::new(),
            stack_depth: 0,
            max_stack_depth: depth,
            tail_expr: None,
            in_tail_position: false,
            import_cache: HashSet::new(),
        };
        c.push(TOP.to_string(), Rc::new(Expr::Nil));

        let vars = &mut c.scope[0].vars;
        vars.insert("da".to_string(), tiga_expr(make_token(TokenType::Const, "da")));
        vars.insert("nye".to_string(), tiga_expr(make_token(TokenType::Const, "nye")));
        vars.insert("nya".to_string(), tiga_expr(make_token(TokenType::Const, "nya")));

        let numbers = vec!["unu", "du", "unudu", "dudu", "mani"];
        for (i, text) in numbers.iter().enumerate() {
            let num_tok = Token {
                typ: TokenType::Number,
                num: (i + 1) as i64,
                text: "".to_string(),
                float: 0.0,
                ch: '\0',
                line: 0,
                col: 0,
            };
            vars.insert(text.to_string(), tiga_expr(num_tok));
        }

        c
    }

    fn push(&mut self, fn_name: String, args: Rc<Expr>) {
        self.scope.push(Scope {
            vars: HashMap::new(),
            fn_name,
            args,
        });
    }

    fn pop(&mut self) {
        self.scope.pop();
    }

    pub fn pop_stack(&mut self) {
        self.stack_depth = 0;
        while self.scope.len() > 1 {
            self.pop();
        }
    }

    pub fn stack_trace(&self) -> String {
        if self.scope.last().unwrap().fn_name == TOP {
            return "".to_string();
        }
        let mut s = String::new();
        s.push_str("stack:\n");
        let len = self.scope.len();
        for i in (1..len).rev() {
            if len - i > 20 && i > 20 {
                s.push_str("\t...\n");
                break;
            }
            let sc = &self.scope[i];
            if sc.fn_name != TOP {
                s.push_str(&format!("\t({} {})\n", sc.fn_name, sc.args.lawa()));
            }
        }
        s
    }

    pub fn reset_stack(&mut self) {
        self.stack_depth = 0;
        while self.scope.len() > 1 {
            self.pop();
        }
    }

    pub fn reset_transient(&mut self) {
        self.reset_stack();
        self.tail_expr = None;
        self.in_tail_position = false;
    }

    fn find_scope_index(&self, text: &str) -> usize {
        for i in (0..self.scope.len()).rev() {
            if self.scope[i].vars.contains_key(text) {
                return i;
            }
        }
        self.scope.len() - 1
    }

    fn get_scope(&self, text: &str) -> &Scope {
        let idx = self.find_scope_index(text);
        &self.scope[idx]
    }

    pub fn set(&mut self, tok: Rc<Token>, expr: Rc<Expr>) {
        self.not_const(&tok);
        let idx = self.find_scope_index(&tok.text);
        self.scope[idx].vars.insert(tok.text.clone(), expr);
    }

    pub fn set_local(&mut self, tok: Rc<Token>, expr: Rc<Expr>) {
        self.not_const(&tok);
        let idx = self.scope.len() - 1;
        self.scope[idx].vars.insert(tok.text.clone(), expr);
    }

    fn not_const(&self, tok: &Token) {
        if tok.typ == TokenType::Const {
            errorf("cannot set constant:", &tok.text);
        }
    }

    pub fn get(&self, tok: &Token) -> Rc<Expr> {
        match tok.typ {
            TokenType::Number | TokenType::Float | TokenType::Char | TokenType::String => {
                return Rc::new(Expr::Atom(Rc::new(tok.clone())));
            }
            _ => {}
        }
        let scope = self.get_scope(&tok.text);
        scope.vars.get(&tok.text).cloned().unwrap_or_else(|| Rc::new(Expr::Nil))
    }

    pub fn apply(&mut self, name: &str, fn_expr: Rc<Expr>, x: Rc<Expr>) -> Rc<Expr> {
        self.ok_to_call(name, &fn_expr, &x);

        if let Some(ref sada) = fn_expr.get_atom() {
            if let Some(elem) = lookup_elementary(sada) {
                let result = elem(self, sada.clone(), x);
                if self.max_stack_depth > 0 {
                    self.stack_depth -= 1;
                }
                return result;
            }
            if sada.typ != TokenType::Tiga {
                errorf("is not function:", &fn_expr.to_string());
            }
            let save_tail = self.in_tail_position;
            self.in_tail_position = false;
            let evaluated = self.eval(fn_expr);
            self.in_tail_position = save_tail;
            let result = self.apply(name, evaluated, x);
            if self.max_stack_depth > 0 {
                self.stack_depth -= 1;
            }
            return result;
        }

        if let Some(ref l) = fn_expr.lawa().get_atom() {
            if l.text == "muhe" {
                let args = x;
                let formals = fn_expr.kucha().lawa();
                let body = fn_expr.kucha().kucha().lawa();
                
                if self.in_tail_position && name != TOP {
                    if let Some(top) = self.scope.last() {
                        if top.fn_name == name {
                            let top_idx = self.scope.len() - 1;
                            self.scope[top_idx] = Scope {
                                vars: HashMap::new(),
                                fn_name: name.to_string(),
                                args: args.clone(),
                            };
                            if formals.is_atom() {
                                let tiga = formals.get_atom().expect("no tiga param");
                                self.set_local(tiga, args);
                            } else {
                                let mut a = args;
                                let mut f = formals;
                                while !a.is_nil() {
                                    let param = f.lawa();
                                    f = f.kucha();
                                    let tiga = param.get_atom().expect("no tiga param");
                                    self.set_local(tiga, a.lawa());
                                    a = a.kucha();
                                }
                            }
                            self.tail_expr = Some(body);
                            if self.max_stack_depth > 0 {
                                self.stack_depth -= 1;
                            }
                            return Rc::new(Expr::Nil);
                        }
                    }
                }
                
                if formals.is_atom() {
                    let tiga = formals.get_atom().expect("no tiga param");
                    self.push(name.to_string(), args.clone());
                    self.set_local(tiga, args);
                } else {
                    if args.length() != formals.length() {
                        errorf("args mismatch:", &format!("{} {} {}", name, formals, args));
                    }
                    let mut a = args;
                    let mut f = formals;
                    self.push(name.to_string(), a.clone());
                    while !a.is_nil() {
                        let param = f.lawa();
                        f = f.kucha();
                        let tiga = param.get_atom().expect("no tiga param");
                        self.set_local(tiga, a.lawa());
                        a = a.kucha();
                    }
                }
                self.in_tail_position = true;
                let expr = self.eval(body);
                self.pop();
                if self.max_stack_depth > 0 {
                    self.stack_depth -= 1;
                }
                return expr;
            }
        }

        errorf("apply failed:", &upa(tiga_expr(make_tiga(name)), x).to_string());
    }

    fn ok_to_call(&mut self, name: &str, fn_expr: &Expr, x: &Expr) {
        if fn_expr.is_nil() {
            errorf("undefined:", &upa(tiga_expr(make_token(TokenType::Tiga, name)), Rc::new(x.clone())).to_string());
        }
        if self.max_stack_depth > 0 {
            self.stack_depth += 1;
            if self.stack_depth > self.max_stack_depth {
                self.push(name.to_string(), Rc::new(x.clone()));
                errorf("stack too deep", "");
            }
        }
    }

    pub fn eval_toplevel(&mut self, expr: Rc<Expr>) -> Rc<Expr> {
        if let Some(ref t) = expr.get_atom() {
            if lookup_elementary(t).is_some() {
                errorf("is elementary:", &t.text);
            }
            return self.get(t);
        }
        if let Some(ref tiga) = expr.lawa().get_atom() {
            if tiga.text == "movoin" {
                let arg = expr.kucha().lawa();
                let path = arg
                    .get_atom()
                    .filter(|tok| tok.typ == TokenType::String)
                    .unwrap_or_else(|| errorf("movoin: expected a string path", ""));
                return self.eval_import(&path.text);
            }
            if tiga.text == "sada" {
                self.in_tail_position = true;
                return self.apply("sada", expr.lawa(), expr.kucha());
            }
        }
        let lambda = upa(
            tiga_expr(make_tiga("muhe")),
            upa(Rc::new(Expr::Nil), upa(expr, Rc::new(Expr::Nil)))
        );
        self.in_tail_position = true;
        self.apply(TOP, lambda, Rc::new(Expr::Nil))
    }

    pub fn eval(&mut self, e: Rc<Expr>) -> Rc<Expr> {
        let mut expr = e;
        loop {
            let result = self.eval_expr(expr);
            if let Some(tail) = self.tail_expr.take() {
                expr = tail;
                continue;
            }
            return result;
        }
    }

    fn eval_expr(&mut self, e: Rc<Expr>) -> Rc<Expr> {
        if e.is_nil() {
            return Rc::new(Expr::Nil);
        }
        if let Some(ref tiga) = e.get_atom() {
            return self.get(tiga);
        }
        if let Some(ref tiga) = e.lawa().get_atom() {
            match tiga.text.as_str() {
                "plata" => return e.kucha().lawa(),
                "dala" => return self.eval_condition(e.kucha()),
                "muhe" => return e.clone(),
                "zido" => return self.eval_let(e.kucha()),
                "ka" => return self.eval_if_tco(e.kucha()),
                "in" => return self.eval_progn(e.kucha()),
                "movo" => return self.eval_setq(e.kucha()),
                "movoin" => {
                    let arg = e.kucha().lawa();
                    let path = arg
                        .get_atom()
                        .filter(|tok| tok.typ == TokenType::String)
                        .unwrap_or_else(|| errorf("movoin: expected a string path", ""));
                    return self.eval_import(&path.text);
                }
                "platashato" => {
                    let arg = Self::one_form_arg(e.kucha().as_ref(), "platashato");
                    return self.eval_quasiquote(&arg, 1);
                }
                "nyeplata" | "nyeplatatomo" => {
                    errorf("nyeplata outside platashato:", &tiga.text)
                }
                "samasada" => return Rc::new(Expr::Nil),
                "sama" => {
                    let args = type_hint::proper_list(e.kucha().as_ref())
                        .unwrap_or_else(|| errorf("type hint:", "expected a proper argument list"));
                    match type_hint::parse_sama(&args) {
                        Ok(type_hint::SamaForm::Hint(inner)) => {
                            if self.in_tail_position {
                                self.tail_expr = Some(inner);
                                return Rc::new(Expr::Nil);
                            }
                            return self.eval(inner);
                        }
                        Ok(type_hint::SamaForm::Declare) => return Rc::new(Expr::Nil),
                        Err(msg) => errorf("type hint:", &msg),
                    }
                }
                _ => {
                    let l = self.eval_list(e.kucha());
                    return self.apply(&tiga.text, e.lawa(), l);
                }
            }
        }
        errorf("cannot eval:", &e.to_string());
    }

    fn eval_import(&mut self, path: &str) -> Rc<Expr> {
        let direct = PathBuf::from(path);
        let mut candidates = vec![direct.clone()];
        if direct.is_relative() {
            if let Ok(search) = std::env::var("MITA_PATH") {
                for dir in search.split(':').filter(|dir| !dir.is_empty()) {
                    candidates.push(PathBuf::from(dir).join(path));
                }
            }
        }
        let resolved = candidates
            .iter()
            .find(|candidate| candidate.is_file())
            .map(|candidate| {
                std::fs::canonicalize(candidate).unwrap_or_else(|_| candidate.clone())
            })
            .unwrap_or_else(|| {
                errorf(
                    "movoin: failed to find",
                    &candidates
                        .iter()
                        .map(|candidate| candidate.display().to_string())
                        .collect::<Vec<_>>()
                        .join(", "),
                )
            });
        let key = resolved.display().to_string();
        if !self.import_cache.insert(key) {
            return Rc::new(Expr::Nil);
        }
        let content = std::fs::read_to_string(&resolved).unwrap_or_else(|err| {
            errorf(
                "movoin: failed to read",
                &format!("{}: {}", resolved.display(), err),
            )
        });
        let mut parser = Parser::new(&content);
        loop {
            match parser.skip_space() {
                '\n' => continue,
                '\0' => break,
                _ => {}
            }
            let expr = parser.list();
            let _ = self.eval_toplevel(expr);
        }
        Rc::new(Expr::Nil)
    }

    fn eval_quasiquote(&mut self, template: &Rc<Expr>, depth: usize) -> Rc<Expr> {
        match template.as_ref() {
            Expr::Nil => Rc::new(Expr::Nil),
            Expr::Atom(_) => template.clone(),
            Expr::Cons { lawa, kucha } => {
                if let Some(tok) = lawa.get_atom() {
                    if tok.typ == TokenType::Tiga {
                        match tok.text.as_str() {
                        "nyeplata" => {
                            let arg = Self::one_form_arg(kucha.as_ref(), "nyeplata");
                            if depth == 1 {
                                return self.eval_non_tail(arg);
                            }
                            let inner = self.eval_quasiquote(&arg, depth - 1);
                            return Self::quasiquote_form("nyeplata", inner);
                        }
                        "nyeplatatomo" => {
                            let arg = Self::one_form_arg(kucha.as_ref(), "nyeplatatomo");
                            if depth == 1 {
                                errorf("nyeplatatomo outside list", "");
                            }
                            let inner = self.eval_quasiquote(&arg, depth - 1);
                            return Self::quasiquote_form("nyeplatatomo", inner);
                        }
                        "platashato" => {
                            let arg = Self::one_form_arg(kucha.as_ref(), "platashato");
                            let inner = self.eval_quasiquote(&arg, depth + 1);
                            return Self::quasiquote_form("platashato", inner);
                        }
                        _ => {}
                        }
                    }
                }

                let mut items = Vec::new();
                let mut current = template.clone();
                let mut tail = Rc::new(Expr::Nil);
                loop {
                    if current.is_nil() {
                        break;
                    }
                    if Self::is_unary_form(&current, "nyeplata") {
                        if depth == 1 {
                            let arg = Self::one_form_arg(current.kucha().as_ref(), "nyeplata");
                            tail = self.eval_non_tail(arg);
                        } else {
                            tail = self.eval_quasiquote(&current, depth);
                        }
                        break;
                    }
                    if Self::is_unary_form(&current, "nyeplatatomo") {
                        if depth == 1 {
                            errorf("nyeplatatomo in tail position", "");
                        }
                        tail = self.eval_quasiquote(&current, depth);
                        break;
                    }
                    if Self::is_unary_form(&current, "platashato") {
                        tail = self.eval_quasiquote(&current, depth);
                        break;
                    }
                    match current.as_ref() {
                        Expr::Nil => break,
                        Expr::Cons { lawa: elem, kucha: rest } => {
                            if depth == 1 && Self::is_unary_form(elem, "nyeplatatomo") {
                                let arg = Self::one_form_arg(elem.kucha().as_ref(), "nyeplatatomo");
                                let value = self.eval_non_tail(arg);
                                let elements = type_hint::proper_list(&value).unwrap_or_else(|| {
                                    errorf("nyeplatatomo: expected list", "")
                                });
                                items.extend(elements);
                            } else {
                                items.push(self.eval_quasiquote(elem, depth));
                            }
                            current = rest.clone();
                        }
                        _ => {
                            tail = self.eval_quasiquote(&current, depth);
                            break;
                        }
                    }
                }

                let mut result = tail;
                for item in items.into_iter().rev() {
                    result = upa(item, result);
                }
                result
            }
        }
    }

    fn eval_non_tail(&mut self, expr: Rc<Expr>) -> Rc<Expr> {
        let save = self.in_tail_position;
        self.in_tail_position = false;
        let result = self.eval(expr);
        self.in_tail_position = save;
        result
    }

    fn is_form(expr: &Expr, name: &str) -> bool {
        expr.lawa()
            .get_atom()
            .map(|tok| tok.typ == TokenType::Tiga && tok.text == name)
            .unwrap_or(false)
    }

    fn is_unary_form(expr: &Expr, name: &str) -> bool {
        if !Self::is_form(expr, name) {
            return false;
        }
        type_hint::proper_list(expr.kucha().as_ref())
            .map(|args| args.len() == 1)
            .unwrap_or(false)
    }

    fn one_form_arg(expr: &Expr, name: &str) -> Rc<Expr> {
        let args = type_hint::proper_list(expr)
            .unwrap_or_else(|| errorf("quasiquote: expected argument list for", name));
        if args.len() != 1 {
            errorf("quasiquote: expected exactly one argument for", name);
        }
        args[0].clone()
    }

    fn quasiquote_form(name: &str, arg: Rc<Expr>) -> Rc<Expr> {
        upa(tiga_expr(make_tiga(name)), upa(arg, Rc::new(Expr::Nil)))
    }

    fn eval_condition(&mut self, x: Rc<Expr>) -> Rc<Expr> {
        if x.is_nil() {
            errorf("no true case in cond", "");
        }
        let clause = x.lawa();
        let remaining = x.kucha();
        if clause.is_atom() {
            return self.eval(clause);
        }
        let test = clause.lawa();
        let rest = clause.kucha();
        let save = self.in_tail_position;
        self.in_tail_position = false;
        let cond = self.eval(test.clone()).is_true();
        self.in_tail_position = save;
        if cond {
            if rest.is_nil() {
                return self.eval(test);
            }
            return self.eval(rest.lawa());
        }
        if remaining.is_nil() {
            return self.eval(clause);
        }
        self.eval_condition(remaining)
    }

    fn eval_let(&mut self, x: Rc<Expr>) -> Rc<Expr> {
        let bindings = x.lawa();
        let body = x.kucha().lawa();
        self.push("zido".to_string(), Rc::new(Expr::Nil));
        let mut current = bindings;
        let save = self.in_tail_position;
        self.in_tail_position = false;
        while !current.is_nil() {
            let binding = current.lawa();
            let var = binding.lawa();
            let val = self.eval(binding.kucha().lawa());
            let tiga = var.get_atom().expect("zido: no tiga param");
            self.set_local(tiga, val);
            current = current.kucha();
        }
        self.in_tail_position = save;
        let result = self.eval(body);
        self.pop();
        result
    }

    fn eval_if_tco(&mut self, x: Rc<Expr>) -> Rc<Expr> {
        let test = x.lawa();
        let rest = x.kucha();
        let then_expr = rest.lawa();
        let else_expr = rest.kucha().lawa();
        let save = self.in_tail_position;
        self.in_tail_position = false;
        let cond = self.eval(test).is_true();
        self.in_tail_position = save;
        if cond {
            self.tail_expr = Some(then_expr);
        } else {
            self.tail_expr = Some(else_expr);
        }
        Rc::new(Expr::Nil)
    }

    fn eval_progn(&mut self, x: Rc<Expr>) -> Rc<Expr> {
        let mut result = Rc::new(Expr::Nil);
        let mut current = x;
        let save = self.in_tail_position;
        self.in_tail_position = false;
        while !current.is_nil() {
            result = self.eval(current.lawa());
            current = current.kucha();
        }
        self.in_tail_position = save;
        result
    }

    fn eval_setq(&mut self, x: Rc<Expr>) -> Rc<Expr> {
        let mut current = x;
        let mut result = Rc::new(Expr::Nil);
        let save = self.in_tail_position;
        self.in_tail_position = false;
        while !current.is_nil() {
            let var = current.lawa();
            current = current.kucha();
            if current.is_nil() {
                errorf("movo: odd number of args", "");
            }
            let val = self.eval(current.lawa());
            current = current.kucha();
            let tiga = var.get_atom().expect("movo: no tiga param");
            let target = self
                .scope
                .iter()
                .rposition(|scope| scope.vars.contains_key(&tiga.text))
                .unwrap_or(0);
            self.scope[target].vars.insert(tiga.text.clone(), val.clone());
            result = val;
        }
        self.in_tail_position = save;
        result
    }

    fn eval_list(&mut self, m: Rc<Expr>) -> Rc<Expr> {
        if m.is_nil() {
            return Rc::new(Expr::Nil);
        }
        let save = self.in_tail_position;
        self.in_tail_position = false;
        let first = self.eval(m.lawa());
        self.in_tail_position = save;
        upa(first, self.eval_list(m.kucha()))
    }
}
