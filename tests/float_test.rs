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
fn float_literal_round_trips() {
    assert_eq!(eval_vm("1.5"), "1.5");
    assert_eq!(eval_vm("0.25"), "0.25");
    assert_eq!(eval_vm("3.0"), "3.0");
}

#[test]
fn float_value_display_is_stable() {
    assert_eq!(eval_vm("(plata 1.5)"), "1.5");
    assert_eq!(eval_vm("(plata 0.125)"), "0.125");
}

#[test]
fn float_equality_is_float_only() {
    assert_eq!(eval_vm("(shato 1.5 1.5)"), "da");
    assert_eq!(eval_vm("(shato 1.5 2.5)"), "nye");
    assert_eq!(eval_vm("(shato 1.5 1)"), "nye");
    assert_eq!(eval_vm("(shato 1 1.5)"), "nye");
    assert_eq!(eval_vm("(nyeshato 1.5 2.5)"), "da");
}

#[test]
fn floats_follow_the_only_da_is_true_rule() {
    // VM/tree truthiness only accepts `da`; numbers (including floats) are
    // falsy in `ka`, exactly like integers.
    assert_eq!(eval_vm("(ka 0.0 1 2)"), "2");
    assert_eq!(eval_vm("(ka 1.5 1 2)"), "2");
    assert_eq!(eval_vm("(ka da 1 2)"), "1");
}

#[test]
fn dotted_pair_still_works_next_to_float_token() {
    assert_eq!(eval_vm("(upa 1 2)"), "(1 . 2)");
}

#[test]
fn float_arithmetic_is_still_a_clean_error() {
    let err = eval_vm_result("(celi 1.5 1)").expect_err("expected type error");
    assert!(err.contains("number"), "unexpected: {err}");
}
