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
fn rationals_are_normalized() {
    assert_eq!(eval_vm("(ratio 2 4)"), "1/2");
    assert_eq!(eval_vm("(ratio -2 -4)"), "1/2");
    assert_eq!(eval_vm("(ratio 2 -4)"), "-1/2");
    assert_eq!(eval_vm("(ratio 4 2)"), "2");
    assert_eq!(eval_vm("(ratio 0 7)"), "0");
}

#[test]
fn rational_arithmetic_and_mixed_promotion() {
    assert_eq!(eval_vm("(celi (ratio 1 2) (ratio 1 3))"), "5/6");
    assert_eq!(eval_vm("(lata (ratio 1 2) (ratio 1 3))"), "1/6");
    assert_eq!(eval_vm("(kuzi (ratio 1 2) (ratio 1 3))"), "1/6");
    assert_eq!(eval_vm("(gusha (ratio 1 2) (ratio 1 4))"), "2");
    assert_eq!(eval_vm("(celi 1 (ratio 1 2))"), "3/2");
    assert_eq!(eval_vm("(celi 1.5 (ratio 1 2))"), "2.0");
    assert_eq!(eval_vm("(gusha (ratio 1 2))"), "2");
}

#[test]
fn rational_comparison_and_predicates() {
    assert_eq!(eval_vm("(shato (ratio 1 2) (ratio 2 4))"), "da");
    assert_eq!(eval_vm("(shato (ratio 2 1) 2)"), "da");
    assert_eq!(eval_vm("(shato (ratio 1 2) 0.5)"), "da");
    assert_eq!(eval_vm("(aba (ratio 1 3) (ratio 1 2))"), "da");
    assert_eq!(eval_vm("(unta (ratio 1 3) (ratio 1 2))"), "nye");
    assert_eq!(eval_vm("(numberp (ratio 1 2))"), "da");
    assert_eq!(eval_vm("(rational? (ratio 1 2))"), "da");
    assert_eq!(eval_vm("(rational? 1)"), "nye");
    assert_eq!(eval_vm("(zerop (ratio 0 5))"), "da");
    assert_eq!(eval_vm("(plusp (ratio 1 2))"), "da");
    assert_eq!(eval_vm("(minusp (ratio -1 2))"), "da");
}

#[test]
fn rational_accessors_and_conversions() {
    assert_eq!(eval_vm("(numerator (ratio 3 4))"), "3");
    assert_eq!(eval_vm("(denominator (ratio 3 4))"), "4");
    assert_eq!(eval_vm("(number->string (ratio 3 4))"), "\"3/4\"");
    assert_eq!(eval_vm("(abs (ratio -3 4))"), "3/4");
    assert_eq!(eval_vm("(floor (ratio 7 2))"), "3");
    assert_eq!(eval_vm("(sqrt (ratio 1 4))"), "0.5");
    assert_eq!(eval_vm("(expt (ratio 1 2) 2)"), "0.25");
}

#[test]
fn rationals_work_as_hash_keys_and_in_lists() {
    assert_eq!(
        eval_vm(
            "(zido ((h (make-hash-table))) (in (hash-set! h (ratio 1 2) 'half) (hash-ref h (ratio 2 4))))"
        ),
        "half"
    );
    assert_eq!(eval_vm("(lawa (upa (ratio 1 2) '()))"), "1/2");
}

#[test]
fn rational_errors_are_clean() {
    let err = eval_vm_result("(ratio 1 0)").expect_err("expected zero denominator");
    assert!(err.contains("division-by-zero"), "unexpected: {err}");

    let err = eval_vm_result("(numerator 1)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");

    let err = eval_vm_result("(mod (ratio 1 2) 1)").expect_err("expected mod error");
    assert!(err.contains("rational"), "unexpected: {err}");

    let err = eval_vm_result("(ratio 1)").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}
