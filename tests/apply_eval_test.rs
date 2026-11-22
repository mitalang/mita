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

fn with_odomu(source: &str) -> String {
    eval_vm(&format!("{}\n{}", include_str!("../odomu.mita"), source))
}

#[test]
fn apply_calls_builtins_and_closures() {
    assert_eq!(eval_vm("(apply celi '(1 2))"), "3");
    assert_eq!(eval_vm("(apply celi 1 '(2 3))"), "6");
    assert_eq!(
        eval_vm("(apply (muhe (a b) (celi a b)) '(2 3))"),
        "5"
    );
    assert_eq!(
        eval_vm("(apply (muhe (a . rest) rest) '(1 2 3))"),
        "(2 3)"
    );
}

#[test]
fn apply_propagates_errors_and_restores_vm_state() {
    let source = "(platasi (muhe (e) (error-kind e))
      (apply (muhe () (gusha 1 0)) '()))";
    assert_eq!(eval_vm(source), "division-by-zero");
}

#[test]
fn eval_compiles_quoted_data() {
    assert_eq!(eval_vm("(eval 42)"), "42");
    assert_eq!(eval_vm("(eval \"x\")"), "\"x\"");
    assert_eq!(eval_vm("(eval (read \"(celi 1 2)\"))"), "3");
    assert_eq!(
        eval_vm("(eval (read \"(plata (plata (1 2)))\"))"),
        "(1 2)"
    );
    assert_eq!(
        eval_vm("(in (eval (read \"(movo x 5)\")) x)"),
        "5"
    );
}

#[test]
fn apply_and_eval_errors_are_clean() {
    for source in [
        "(apply celi)",
        "(apply (muhe (x) x) 1)",
        "(apply 1 '())",
    ] {
        let err = eval_vm_result(source).expect_err("expected apply error");
        assert!(
            err.contains("arity") || err.contains("type"),
            "source: {source}, unexpected: {err}"
        );
    }

    let err = eval_vm_result("(eval (vector 1 2))").expect_err("expected eval type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(eval)").expect_err("expected eval arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}

#[test]
fn apply_works_from_odomu_higher_order_code() {
    let source = "(apply (muhe (f x) (muhemovo f x))
      (tiga (muhe (n) (celi n 1)) 4))";
    assert_eq!(with_odomu(source), "5");
}
