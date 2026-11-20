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
fn basic_char_literals_round_trip() {
    assert_eq!(eval_vm("#\\a"), "#\\a");
    assert_eq!(eval_vm("#\\Z"), "#\\Z");
    assert_eq!(eval_vm("#\\#"), "#\\#");
    assert_eq!(eval_vm("#\\("), "#\\(");
}

#[test]
fn named_char_literals() {
    assert_eq!(eval_vm("#\\space"), "#\\space");
    assert_eq!(eval_vm("#\\newline"), "#\\newline");
    assert_eq!(eval_vm("#\\tab"), "#\\tab");
    assert_eq!(eval_vm("#\\return"), "#\\return");
    assert_eq!(eval_vm("#\\nul"), "#\\nul");
    assert_eq!(eval_vm("#\\backslash"), "#\\\\");
}

#[test]
fn hex_char_literals() {
    assert_eq!(eval_vm("#\\x41"), "#\\A");
    assert_eq!(eval_vm("#\\x30"), "#\\0");
    assert_eq!(eval_vm("#\\x0"), "#\\nul");
}

#[test]
fn unknown_char_names_are_clean_errors() {
    let err = eval_vm_result("#\\foo").expect_err("expected unknown char error");
    assert!(err.contains("character name"), "unexpected: {err}");
    let err = eval_vm_result("#\\").expect_err("expected unterminated char error");
    assert!(err.contains("character literal"), "unexpected: {err}");
}

#[test]
fn chars_compare_only_with_chars() {
    assert_eq!(eval_vm("(shato #\\a #\\a)"), "da");
    assert_eq!(eval_vm("(shato #\\a #\\b)"), "nye");
    assert_eq!(eval_vm("(nyeshato #\\a #\\b)"), "da");
    assert_eq!(eval_vm("(shato #\\a \"a\")"), "nye");
    assert_eq!(eval_vm("(shato 97 #\\a)"), "nye");
}

#[test]
fn chars_are_not_numbers() {
    assert_eq!(eval_vm("(numberp #\\a)"), "nye");
    let err = eval_vm_result("(celi #\\a 1)").expect_err("expected type error");
    assert!(err.contains("number"), "unexpected: {err}");
}

#[test]
fn chars_work_in_quotes_and_lists() {
    assert_eq!(eval_vm("'#\\a"), "#\\a");
    assert_eq!(eval_vm("(lawa (upa #\\a '()))"), "#\\a");
    assert_eq!(eval_vm("(upa #\\a #\\b)"), "(#\\a . #\\b)");
}

#[test]
fn chars_follow_the_only_da_is_true_rule() {
    assert_eq!(eval_vm("(ka #\\a 1 2)"), "2");
    assert_eq!(eval_vm("(ka da 1 2)"), "1");
}
