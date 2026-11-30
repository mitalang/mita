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
fn complex_literals_and_accessors() {
    assert_eq!(eval_vm("(complex 1 2)"), "1+2i");
    assert_eq!(eval_vm("(complex 0 1)"), "i");
    assert_eq!(eval_vm("(complex 0 -1)"), "-i");
    assert_eq!(eval_vm("(complex 1 0)"), "1");
    assert_eq!(eval_vm("(complex? (complex 1 2))"), "da");
    assert_eq!(eval_vm("(complex? 1)"), "nye");
    assert_eq!(eval_vm("(real-part (complex 1 2))"), "1.0");
    assert_eq!(eval_vm("(imag-part (complex 1 2))"), "2.0");
    assert_eq!(eval_vm("(conjugate (complex 1 2))"), "1-2i");
    assert_eq!(eval_vm("(number->string (complex 1 -2))"), "\"1-2i\"");
}

#[test]
fn complex_arithmetic_and_promotion() {
    assert_eq!(eval_vm("(celi (complex 1 2) (complex 3 4))"), "4+6i");
    assert_eq!(eval_vm("(lata (complex 1 2) (complex 3 4))"), "-2-2i");
    assert_eq!(eval_vm("(kuzi (complex 1 2) (complex 3 4))"), "-5+10i");
    assert_eq!(eval_vm("(gusha (complex 1 2) (complex 3 -4))"), "-0.2+0.4i");
    assert_eq!(eval_vm("(celi (complex 1 2) 3)"), "4+2i");
    assert_eq!(eval_vm("(celi (complex 1 2) (ratio 1 2))"), "1.5+2i");
    assert_eq!(eval_vm("(gusha (complex 0 2))"), "-0.5i");
}

#[test]
fn complex_equality_abs_and_sign() {
    assert_eq!(eval_vm("(shato (complex 1 0) 1)"), "da");
    assert_eq!(eval_vm("(shato (complex 1 2) (complex 1 2))"), "da");
    assert_eq!(eval_vm("(shato (complex 1 2) 1)"), "nye");
    assert_eq!(eval_vm("(abs (complex 3 4))"), "5.0");
    assert_eq!(eval_vm("(zerop (complex 0 0))"), "da");
    assert_eq!(eval_vm("(numberp (complex 1 2))"), "da");
}

#[test]
fn complex_hash_keys() {
    assert_eq!(
        eval_vm(
            "(zido ((h (mitotiga))) (in (mitotigamovo h (complex 1 2) 'c) (mitotigamito h (complex 1 2))))"
        ),
        "c"
    );
}

#[test]
fn complex_errors_are_clean() {
    let err = eval_vm_result("(gusha (complex 1 2) (complex 0 0))")
        .expect_err("expected division by zero");
    assert!(err.contains("division-by-zero"), "unexpected: {err}");

    let err = eval_vm_result("(mod (complex 1 2) 1)").expect_err("expected mod error");
    assert!(err.contains("complex"), "unexpected: {err}");

    let err = eval_vm_result("(sqrt (complex 1 2))").expect_err("expected sqrt error");
    assert!(err.contains("complex"), "unexpected: {err}");

    let err = eval_vm_result("(expt (complex 1 2) 2)").expect_err("expected expt error");
    assert!(err.contains("complex"), "unexpected: {err}");

    let err = eval_vm_result("(floor (complex 1 2))").expect_err("expected floor error");
    assert!(err.contains("real"), "unexpected: {err}");
}
