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

fn eval_vm(source: &str) -> String {
    let mut vm = VM::new();
    register_all(&mut vm);
    let (func, globals) = Compiler::compile_toplevel(&parse_all(source));
    for (name, value) in globals {
        vm.define_global(&name, value);
    }
    let closure = Rc::new(Closure {
        func: Rc::new(func),
        upvalues: Vec::new(),
    });
    format!("{}", vm.run(closure))
}

fn eval_vm_result(source: &str) -> Result<String, String> {
    match catch_unwind(AssertUnwindSafe(|| eval_vm(source))) {
        Ok(value) => Ok(value),
        Err(payload) => {
            if let Some(err) = payload.downcast_ref::<mita::Error>() {
                Err(err.0.clone())
            } else if let Some(err) = payload.downcast_ref::<mita::vm::error::RuntimeError>() {
                Err(format!("{}: {}", err.kind, err.message))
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
fn regex_match_and_find() {
    assert_eq!(eval_vm("(regex-match? \"^a.*z$\" \"abcz\")"), "da");
    assert_eq!(eval_vm("(regex-match? \"^a.*z$\" \"abc\")"), "nye");
    assert_eq!(eval_vm("(regex-find \"[0-9]+\" \"abc123def\")"), "\"123\"");
    assert_eq!(eval_vm("(regex-find \"[0-9]+\" \"abc\")"), "nil");
}

#[test]
fn regex_replace_and_split() {
    assert_eq!(
        eval_vm("(regex-replace \"[0-9]+\" \"a1b22c\" \"#\")"),
        "\"a#b#c\""
    );
    assert_eq!(
        eval_vm("(regex-split \"[,;]\" \"a,b;c\")"),
        "#(\"a\" \"b\" \"c\")"
    );
    assert_eq!(
        eval_vm("(regex-split \"[,;]\" \"abc\")"),
        "#(\"abc\")"
    );
}

#[test]
fn regex_errors_are_clean() {
    let err = eval_vm_result("(regex-match? \"[\" \"x\")").expect_err("expected regex error");
    assert!(err.contains("regex"), "unexpected: {err}");
    assert!(
        err.to_lowercase().contains("regular expression"),
        "unexpected: {err}"
    );
    let err = eval_vm_result("(regex-find 1 \"x\")").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(regex-split \"x\")").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}

#[test]
fn regex_captures_returns_full_match_and_groups() {
    assert_eq!(
        eval_vm("(regex-captures \"([0-9]+)-([a-z]+)\" \"x 123-abc y\")"),
        "#(\"123-abc\" \"123\" \"abc\")"
    );
    assert_eq!(
        eval_vm("(regex-captures \"([0-9]+)?(x)\" \"x\")"),
        "#(\"x\" nil \"x\")"
    );
    assert_eq!(eval_vm("(regex-captures \"z\" \"abc\")"), "nil");
}
