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
fn empty_hash_table() {
    assert_eq!(eval_vm("(make-hash-table)"), "#<hash-table 0>");
    assert_eq!(eval_vm("(hash-count (make-hash-table))"), "0");
    assert_eq!(eval_vm("(hash? (make-hash-table))"), "da");
    assert_eq!(eval_vm("(hash? '())"), "nye");
}

#[test]
fn set_ref_overwrite_and_delete() {
    assert_eq!(
        eval_vm("(movo t (make-hash-table)) (hash-set! t 'a 1) (hash-ref t 'a)"),
        "1"
    );
    assert_eq!(
        eval_vm(
            "(movo t (make-hash-table)) (hash-set! t 'a 1) (hash-set! t 'a 2) (hash-count t)"
        ),
        "1"
    );
    assert_eq!(
        eval_vm("(movo t (make-hash-table)) (hash-set! t 'a 1) (hash-has-key? t 'a)"),
        "da"
    );
    assert_eq!(
        eval_vm(
            "(movo t (make-hash-table)) (hash-set! t 'a 1) (hash-delete! t 'a) (hash-count t)"
        ),
        "0"
    );
    assert_eq!(
        eval_vm(
            "(movo t (make-hash-table)) (hash-set! t 'a 1) (hash-delete! t 'a) (hash-has-key? t 'a)"
        ),
        "nye"
    );
}

#[test]
fn missing_keys_and_defaults() {
    let err = eval_vm_result(
        "(movo t (make-hash-table)) (hash-ref t 'missing)",
    )
    .expect_err("expected missing key error");
    assert!(err.contains("key"), "unexpected: {err}");
    assert_eq!(
        eval_vm("(movo t (make-hash-table)) (hash-ref t 'missing 42)"),
        "42"
    );
}

#[test]
fn atom_key_types() {
    let source = "(movo t (make-hash-table))
      (hash-set! t \"s\" 1)
      (hash-set! t 2 2)
      (hash-set! t #\\a 3)
      (hash-set! t da 4)
      (hash-set! t nil 5)
      (hash-set! t 1.5 6)
      (hash-count t)";
    assert_eq!(eval_vm(source), "6");

    assert_eq!(
        eval_vm("(movo t (make-hash-table)) (hash-set! t #\\a 3) (hash-ref t #\\a)"),
        "3"
    );
    assert_eq!(
        eval_vm("(movo t (make-hash-table)) (hash-set! t da 4) (hash-ref t da)"),
        "4"
    );
    assert_eq!(
        eval_vm("(movo t (make-hash-table)) (hash-set! t nil 5) (hash-ref t nil)"),
        "5"
    );
    assert_eq!(
        eval_vm("(movo t (make-hash-table)) (hash-set! t 1.0 1) (hash-ref t 1.0)"),
        "1"
    );
    assert_eq!(
        eval_vm("(movo t (make-hash-table)) (hash-set! t 1.0 1) (hash-has-key? t 1)"),
        "nye"
    );
}

#[test]
fn keys_and_values_lists() {
    assert_eq!(
        eval_vm("(movo t (make-hash-table)) (hash-set! t 'a 7) (hash-keys t)"),
        "(a)"
    );
    assert_eq!(
        eval_vm("(movo t (make-hash-table)) (hash-set! t 'a 7) (hash-values t)"),
        "(7)"
    );
    assert_eq!(
        eval_vm("(movo t (make-hash-table)) (hash-set! t \"s\" 7) (hash-keys t)"),
        "(\"s\")"
    );
}

#[test]
fn hash_equality_is_identity() {
    assert_eq!(
        eval_vm("(movo t (make-hash-table)) (shato t t)"),
        "da"
    );
    assert_eq!(
        eval_vm("(shato (make-hash-table) (make-hash-table))"),
        "nye"
    );
}

#[test]
fn hash_errors_are_clean() {
    for source in [
        "(movo t (make-hash-table)) (hash-set! t '(1) 1)",
        "(movo t (make-hash-table)) (hash-set! t (vector 1) 1)",
        "(hash-ref 1 'a)",
        "(hash-count '())",
        "(hash-set! (make-hash-table) 'a)",
    ] {
        let err = eval_vm_result(source).expect_err("expected error");
        assert!(
            err.contains("type") || err.contains("arity"),
            "source: {source}, unexpected: {err}"
        );
    }
}
