use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use mita::compiler::Compiler;
use mita::vm::builtins::register_all;
use mita::vm::value::Closure;
use mita::vm::VM;
use mita::{Expr, Parser};

fn parse_all(source: &str) -> Vec<Rc<Expr>> {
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

fn new_vm() -> VM {
    let mut vm = VM::new();
    register_all(&mut vm);
    vm
}

fn run_exprs(vm: &mut VM, exprs: &[Rc<Expr>]) -> String {
    let (func, globals) = Compiler::compile_toplevel(exprs);
    for (name, value) in globals {
        vm.define_global(&name, value);
    }
    let closure = Rc::new(Closure {
        func: Rc::new(func),
        upvalues: Vec::new(),
    });
    format!("{}", vm.run(closure))
}

fn eval_vm(source: &str) -> String {
    let mut vm = new_vm();
    run_exprs(&mut vm, &parse_all(source))
}

fn eval_vm_result(source: &str) -> Result<String, String> {
    match catch_unwind(AssertUnwindSafe(|| eval_vm(source))) {
        Ok(value) => Ok(value),
        Err(payload) => {
            if let Some(err) = payload.downcast_ref::<mita::Error>() {
                Err(err.0.clone())
            } else if let Some(err) = payload.downcast_ref::<mita::vm::error::RuntimeError>() {
                Err(err.to_string())
            } else if let Some(err) = payload.downcast_ref::<&str>() {
                Err((*err).to_string())
            } else if let Some(err) = payload.downcast_ref::<String>() {
                Err(err.clone())
            } else {
                Err("panic".to_string())
            }
        }
    }
}

#[test]
fn identifiers_accept_lisp_punctuation() {
    let source = "(sada ((foo-bar (muhe (x) (celi x 1))) \
                       (string? (muhe (x) (shato x \"a\"))) \
                       (set! (muhe (x) x)) \
                       (+ (muhe (a b) (celi a b))))) \
                  (in (foo-bar 2) (string? \"a\") (set! 5) (+ 2 3))";
    assert_eq!(eval_vm(source), "5");
}

#[test]
fn identifiers_allow_operator_names_and_hyphenated_forms() {
    let source = "(sada ((- (muhe (a b) (lata a b))))) \
                  (in (- 5 2) (guard (muhe (e) 0) (unwind-protect 42 1)))";
    assert_eq!(eval_vm(source), "42");
}

#[test]
fn negative_numbers_still_lex_as_numbers() {
    assert_eq!(eval_vm("(celi -1 2)"), "1");
}

#[test]
fn string_escapes_are_interpreted() {
    assert_eq!(eval_vm("(sys_string_length \"a\\nb\")"), "3");
    assert_eq!(eval_vm("(sys_string_find \"a\\nb\" \"\\n\")"), "1");
    assert_eq!(eval_vm("(sys_string_length \"a\\tb\")"), "3");
    assert_eq!(eval_vm("(sys_string_length \"\\\\\")"), "1");
    assert_eq!(eval_vm("(sys_string_length \"\\\"\")"), "1");
    assert_eq!(eval_vm("(shato \"a\\nb\" \"a\nb\")"), "da");
    assert_eq!(eval_vm("(shato \"a\\tb\" \"a\tb\")"), "da");
    assert_eq!(eval_vm("(sys_string_find \"a\\nb\" \"n\")"), "-1");
}

#[test]
fn block_comments_are_skipped() {
    let source = "(celi 1 2) #| comment (gusha unu 0) |# (celi 3 4)";
    assert_eq!(eval_vm(source), "7");
}

#[test]
fn nested_block_comments_are_skipped() {
    let source = "(celi 1 2) #| outer #| inner |# outer |# (celi 3 4)";
    assert_eq!(eval_vm(source), "7");
}

#[test]
fn unterminated_block_comment_errors() {
    let err = eval_vm_result("(celi 1 2) #| no end").expect_err("expected comment error");
    assert!(err.contains("block comment"), "unexpected: {err}");
}

fn panic_text<T>(result: std::thread::Result<T>) -> String {
    match result {
        Ok(_) => "no panic".to_string(),
        Err(payload) => {
            if let Some(err) = payload.downcast_ref::<mita::Error>() {
                err.0.clone()
            } else if let Some(err) = payload.downcast_ref::<&str>() {
                (*err).to_string()
            } else if let Some(err) = payload.downcast_ref::<String>() {
                err.clone()
            } else {
                "panic".to_string()
            }
        }
    }
}

#[test]
fn lexer_tracks_line_and_column() {
    use mita::token::Lexer;

    let mut lex = Lexer::new("a\n  b");
    let a = lex.next_token();
    assert_eq!((a.line, a.col), (1, 1));
    let b = lex.next_token();
    assert_eq!((b.line, b.col), (2, 3));
}

#[test]
fn parser_errors_include_line_and_column() {
    let msg = panic_text(catch_unwind(AssertUnwindSafe(|| {
        let mut parser = Parser::new("(a . )");
        let _ = parser.sexpr();
    })));
    assert!(msg.contains("1:6"), "unexpected: {msg}");

    let msg = panic_text(catch_unwind(AssertUnwindSafe(|| {
        let mut parser = Parser::new("(a\n . )");
        let _ = parser.sexpr();
    })));
    assert!(msg.contains("2:4"), "unexpected: {msg}");
}

#[test]
fn parser_tokens_keep_positions() {
    let mut parser = Parser::new("(gusha unu 0)");
    let expr = parser.list();
    let head = expr.lawa().get_atom().expect("head atom");
    assert_eq!((head.line, head.col), (1, 2));
}
