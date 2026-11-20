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
fn binary_bitwise_operations() {
    assert_eq!(eval_vm("(logand 12 10)"), "8");
    assert_eq!(eval_vm("(logior 12 10)"), "14");
    assert_eq!(eval_vm("(logxor 12 10)"), "6");
    assert_eq!(eval_vm("(lognot 0)"), "-1");
    assert_eq!(eval_vm("(lognot (lata 1))"), "0");
}

#[test]
fn variadic_bitwise_operations_use_identities() {
    assert_eq!(eval_vm("(logand)"), "-1");
    assert_eq!(eval_vm("(logior)"), "0");
    assert_eq!(eval_vm("(logxor)"), "0");
    assert_eq!(eval_vm("(logand 15 7 3)"), "3");
    assert_eq!(eval_vm("(logior 1 2 4)"), "7");
    assert_eq!(eval_vm("(logxor 1 2 4)"), "7");
}

#[test]
fn arithmetic_shifts_both_directions() {
    assert_eq!(eval_vm("(ash 1 3)"), "8");
    assert_eq!(eval_vm("(ash 8 (lata 2))"), "2");
    assert_eq!(eval_vm("(ash 1 62)"), "4611686018427387904");
    assert_eq!(eval_vm("(ash 1 64)"), "0");
    assert_eq!(eval_vm("(ash 8 -100)"), "0");
}

#[test]
fn bitwise_operations_reject_floats() {
    let err = eval_vm_result("(logand 1.5 1)").expect_err("expected type error");
    assert!(err.contains("number"), "unexpected: {err}");
    let err = eval_vm_result("(ash 1.0 2)").expect_err("expected type error");
    assert!(err.contains("number"), "unexpected: {err}");
}

#[test]
fn bitwise_arity_errors_are_clean() {
    let err = eval_vm_result("(lognot)").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
    let err = eval_vm_result("(ash 1)").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}

const MAX: &str = "9223372036854775807";
const MIN: &str = "(lata (lata 9223372036854775807) 1)";

#[test]
fn integer_overflow_is_a_clean_runtime_error() {
    for source in [
        format!("(celi {} 1)", MAX),
        format!("(kuzi {} 2)", MAX),
        format!("(lata (lata {}))", MIN),
        format!("(abs {})", MIN),
        format!("(gusha {} (lata 1))", MIN),
        format!("(mod {} (lata 1))", MIN),
        "(expt 2 63)".to_string(),
    ] {
        let err = eval_vm_result(&source).expect_err("expected overflow error");
        assert!(
            err.contains("overflow"),
            "source: {source}, unexpected: {err}"
        );
    }
}

#[test]
fn normal_integer_arithmetic_still_works_after_checked_ops() {
    assert_eq!(eval_vm("(celi 1 2)"), "3");
    assert_eq!(eval_vm("(kuzi 6 7)"), "42");
    assert_eq!(eval_vm("(expt 2 62)"), "4611686018427387904");
    assert_eq!(eval_vm("(celi 1.5 2)"), "3.5");
}
