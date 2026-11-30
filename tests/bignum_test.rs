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
fn bigint_construction_and_formatting() {
    assert_eq!(
        eval_vm("(bigint \"123456789012345678901234567890\")"),
        "123456789012345678901234567890"
    );
    assert_eq!(eval_vm("(bigint 42)"), "42");
    assert_eq!(eval_vm("(bigint \"-0012\")"), "-12");
    assert_eq!(eval_vm("(bignum? (bigint \"1\"))"), "da");
    assert_eq!(eval_vm("(bignum? 1)"), "nye");
    assert_eq!(
        eval_vm("(number->string (bigint \"-12345678901234567890\"))"),
        "\"-12345678901234567890\""
    );
}

#[test]
fn bigint_arithmetic() {
    assert_eq!(
        eval_vm("(celi (bigint \"99999999999999999999\") 1)"),
        "100000000000000000000"
    );
    assert_eq!(
        eval_vm("(lata (bigint \"100000000000000000000\") 1)"),
        "99999999999999999999"
    );
    assert_eq!(
        eval_vm("(kuzi (bigint \"12345678901234567890\") (bigint \"9876543210\"))"),
        "121932631124828532111263526900"
    );
    assert_eq!(
        eval_vm("(gusha (bigint \"12345678901234567890\") (bigint \"9876543210\"))"),
        "1249999988"
    );
    assert_eq!(
        eval_vm("(mod (bigint \"12345678901234567890\") (bigint \"9876543210\"))"),
        "7253086410"
    );
    assert_eq!(eval_vm("(expt (bigint \"10\") 20)"), "100000000000000000000");
    assert_eq!(eval_vm("(abs (bigint \"-99999999999999999999\"))"), "99999999999999999999");
}

#[test]
fn bigint_comparison_and_mixed_numeric_promotion() {
    assert_eq!(eval_vm("(shato (bigint \"123\") 123)"), "da");
    assert_eq!(eval_vm("(shato (bigint \"123\") 124)"), "nye");
    assert_eq!(
        eval_vm("(aba (bigint \"99999999999999999999\") (bigint \"100000000000000000000\"))"),
        "da"
    );
    assert_eq!(eval_vm("(celi (bigint \"1\") 1.5)"), "2.5");
    assert_eq!(eval_vm("(celi (bigint \"1\") (ratio 1 2))"), "1.5");
    assert_eq!(eval_vm("(sqrt (bigint \"100\"))"), "10.0");
    assert_eq!(eval_vm("(floor (bigint \"123\"))"), "123");
}

#[test]
fn bigint_hash_keys_and_sharing() {
    assert_eq!(
        eval_vm(
            "(zido ((h (mitotiga))) (in (mitotigamovo h (bigint \"12345678901234567890\") 'big) (mitotigamito h (bigint \"12345678901234567890\"))))"
        ),
        "big"
    );
    assert_eq!(
        eval_vm("(lawa (upa (bigint \"12345678901234567890\") '()))"),
        "12345678901234567890"
    );
}

#[test]
fn bigint_errors_are_clean() {
    let err = eval_vm_result("(bigint \"12x\")").expect_err("expected parse error");
    assert!(err.contains("bigint"), "unexpected: {err}");
    let err = eval_vm_result("(bigint)").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
    let err = eval_vm_result("(gusha (bigint \"1\") (bigint \"0\"))")
        .expect_err("expected division by zero");
    assert!(err.contains("division-by-zero"), "unexpected: {err}");
    let err = eval_vm_result("(bigint 1.5)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
}
