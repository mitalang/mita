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
fn struct_construction_and_printing() {
    assert_eq!(eval_vm("(make-struct 'point 1 2)"), "#<point 1 2>");
    assert_eq!(eval_vm("(make-struct 'empty)"), "#<empty>");
    assert_eq!(
        eval_vm("(make-struct 'pair \"x\" #\\a)"),
        "#<pair \"x\" #\\a>"
    );
}

#[test]
fn struct_predicate_and_accessors() {
    assert_eq!(eval_vm("(struct? (make-struct 'point 1 2))"), "da");
    assert_eq!(eval_vm("(struct? '(1 2))"), "nye");
    assert_eq!(eval_vm("(struct-name (make-struct 'point 1 2))"), "point");
    assert_eq!(eval_vm("(struct-length (make-struct 'point 1 2))"), "2");
    assert_eq!(eval_vm("(struct-ref (make-struct 'point 1 2) 1)"), "2");
}

#[test]
fn struct_set_mutates_and_returns_value() {
    assert_eq!(
        eval_vm("(movo p (make-struct 'point 1 2)) (struct-set! p 1 9) p"),
        "#<point 1 9>"
    );
    assert_eq!(
        eval_vm("(movo p (make-struct 'point 1 2)) (struct-set! p 1 9)"),
        "9"
    );
}

#[test]
fn struct_equality_is_identity() {
    assert_eq!(
        eval_vm("(movo p (make-struct 'point 1 2)) (shato p p)"),
        "da"
    );
    assert_eq!(
        eval_vm("(shato (make-struct 'point 1 2) (make-struct 'point 1 2))"),
        "nye"
    );
}

#[test]
fn struct_errors_are_clean() {
    for source in [
        "(struct-ref (make-struct 'point 1) 1)",
        "(struct-set! (make-struct 'point 1) 1 2)",
        "(struct-ref (make-struct 'point 1) (lata 1))",
    ] {
        let err = eval_vm_result(source).expect_err("expected index error");
        assert!(err.contains("index"), "source: {source}, unexpected: {err}");
    }
    for source in [
        "(make-struct 1 2)",
        "(struct-name '(1))",
        "(struct-length 1)",
        "(struct-ref \"x\" 0)",
    ] {
        let err = eval_vm_result(source).expect_err("expected type error");
        assert!(err.contains("type"), "source: {source}, unexpected: {err}");
    }
    let err = eval_vm_result("(make-struct)").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}
