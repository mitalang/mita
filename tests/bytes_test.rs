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
fn bytes_construction_and_printing() {
    assert_eq!(eval_vm("(bytes 1 2 255)"), "#u8(1 2 255)");
    assert_eq!(eval_vm("(bytes)"), "#u8()");
    assert_eq!(eval_vm("(make-bytes 3 0)"), "#u8(0 0 0)");
    assert_eq!(eval_vm("(make-bytes 2)"), "#u8(0 0)");
    assert_eq!(eval_vm("(bytes? (bytes 1))"), "da");
    assert_eq!(eval_vm("(bytes? (vector 1))"), "nye");
}

#[test]
fn bytes_length_ref_and_set() {
    assert_eq!(eval_vm("(bytes-length (bytes 1 2))"), "2");
    assert_eq!(eval_vm("(bytes-ref (bytes 1 2) 1)"), "2");
    assert_eq!(
        eval_vm("(movo b (bytes 1 2)) (bytes-set! b 0 9) b"),
        "#u8(9 2)"
    );
    assert_eq!(
        eval_vm("(movo b (bytes 1 2)) (bytes-set! b 0 9)"),
        "9"
    );
}

#[test]
fn bytes_list_conversions() {
    assert_eq!(eval_vm("(bytes->list (bytes 1 2))"), "(1 2)");
    assert_eq!(eval_vm("(bytes->list (bytes))"), "nil");
    assert_eq!(eval_vm("(list->bytes '(1 2))"), "#u8(1 2)");
    assert_eq!(eval_vm("(list->bytes '())"), "#u8()");
}

#[test]
fn bytes_equality_is_structural() {
    assert_eq!(eval_vm("(shato (bytes 1 2) (bytes 1 2))"), "da");
    assert_eq!(eval_vm("(shato (bytes 1 2) (bytes 1 3))"), "nye");
    assert_eq!(eval_vm("(shato (bytes 1) (vector 1))"), "nye");
}

#[test]
fn byte_range_and_index_errors_are_clean() {
    for source in [
        "(bytes 256)",
        "(bytes (lata 1))",
        "(make-bytes 1 300)",
        "(bytes-set! (bytes 1) 0 256)",
        "(list->bytes '(256))",
    ] {
        let err = eval_vm_result(source).expect_err("expected range error");
        assert!(err.contains("range"), "source: {source}, unexpected: {err}");
    }
    for source in [
        "(make-bytes (lata 1))",
        "(bytes-ref (bytes 1) 1)",
        "(bytes-set! (bytes 1) 1 0)",
    ] {
        let err = eval_vm_result(source).expect_err("expected index error");
        assert!(err.contains("index"), "source: {source}, unexpected: {err}");
    }
}

#[test]
fn byte_type_and_arity_errors_are_clean() {
    for source in [
        "(bytes 1.5)",
        "(bytes-ref '(1) 0)",
        "(bytes-length (vector 1))",
        "(list->bytes (upa 1 2))",
        "(bytes-set! (bytes 1) 0.0 1)",
    ] {
        let err = eval_vm_result(source).expect_err("expected type error");
        assert!(err.contains("type"), "source: {source}, unexpected: {err}");
    }
    let err = eval_vm_result("(bytes-ref (bytes 1))").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}
