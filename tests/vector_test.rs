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
fn vector_construction_and_printing() {
    assert_eq!(eval_vm("(vector 1 2 3)"), "#(1 2 3)");
    assert_eq!(eval_vm("(vector)"), "#()");
    assert_eq!(eval_vm("(vector 1 \"x\" #\\a (vector 2))"), "#(1 \"x\" #\\a #(2))");
    assert_eq!(eval_vm("(make-vector 3 0)"), "#(0 0 0)");
    assert_eq!(eval_vm("(make-vector 2)"), "#(nil nil)");
}

#[test]
fn vector_length_ref_and_set() {
    assert_eq!(eval_vm("(vector-length (vector 1 2 3))"), "3");
    assert_eq!(eval_vm("(vector-ref (vector 1 2 3) 1)"), "2");
    assert_eq!(
        eval_vm("(movo v (vector 1 2 3)) (vector-set! v 1 9) v"),
        "#(1 9 3)"
    );
    assert_eq!(
        eval_vm("(movo v (vector 1)) (vector-set! v 0 5)"),
        "5"
    );
}

#[test]
fn vector_predicate_and_conversions() {
    assert_eq!(eval_vm("(vector? (vector))"), "da");
    assert_eq!(eval_vm("(vector? '(1))"), "nye");
    assert_eq!(eval_vm("(vector->list (vector 1 2))"), "(1 2)");
    assert_eq!(eval_vm("(vector->list (vector))"), "nil");
    assert_eq!(eval_vm("(list->vector '(1 2))"), "#(1 2)");
    assert_eq!(eval_vm("(list->vector '())"), "#()");
}

#[test]
fn vector_equality_is_structural() {
    assert_eq!(eval_vm("(shato (vector 1 2) (vector 1 2))"), "da");
    assert_eq!(eval_vm("(shato (vector 1 2) (vector 1 3))"), "nye");
    assert_eq!(eval_vm("(shato (vector) (vector))"), "da");
    assert_eq!(eval_vm("(shato (vector 1) '(1))"), "nye");
}

#[test]
fn vector_errors_are_clean() {
    for source in [
        "(vector-ref (vector 1) 1)",
        "(vector-ref (vector 1) (lata 1))",
        "(vector-set! (vector 1) 1 0)",
        "(make-vector (lata 1))",
    ] {
        let err = eval_vm_result(source).expect_err("expected index error");
        assert!(err.contains("index"), "source: {source}, unexpected: {err}");
    }
    for source in [
        "(vector-length '(1))",
        "(vector-ref '(1) 0)",
        "(vector-set! '(1) 0 2)",
        "(vector->list '(1))",
        "(list->vector (upa 1 2))",
        "(make-vector 1.5)",
    ] {
        let err = eval_vm_result(source).expect_err("expected type error");
        assert!(err.contains("type"), "source: {source}, unexpected: {err}");
    }
}
