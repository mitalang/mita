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

fn cycle_result(setup: &str) -> String {
    let source = format!(
        "{}\n(movo before (pupumani))
         (movo root 0)
         (movo cleared (pupu))
         (movo after (pupumani))
         (vector (aba 0 cleared) (aba after before))",
        setup
    );
    eval_vm(&source)
}

#[test]
fn vector_cycles_are_collected() {
    assert_eq!(
        cycle_result(
            "(movo root (vector 1 2))
             (vector-set! root 0 root)"
        ),
        "#(da da)"
    );
}

#[test]
fn hash_and_struct_cycles_are_collected() {
    assert_eq!(
        cycle_result(
            "(movo root (make-hash-table))
             (hash-set! root 'self root)"
        ),
        "#(da da)"
    );
    assert_eq!(
        cycle_result(
            "(movo root (make-struct 'node 0))
             (struct-set! root 0 root)"
        ),
        "#(da da)"
    );
}

#[test]
fn closure_and_cell_cycles_are_collected() {
    let setup = "(movo root
      (zido ((holder (vector 0)))
        (vector-set! holder 0 (muhe () holder))
        (vector-ref holder 0)))";
    assert_eq!(cycle_result(setup), "#(da da)");
}

#[test]
fn reachable_values_survive_gc() {
    let source = "(movo v (vector 1 2))
      (movo before (pupumani))
      (movo cleared (pupu))
      (movo after (pupumani))
      (vector (vector-ref v 0) (aba 0 before) (aba 0 after))";
    assert_eq!(eval_vm(source), "#(1 da da)");
}

#[test]
fn gc_arity_errors_are_clean() {
    let err = eval_vm_result("(pupu 1)").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
    let err = eval_vm_result("(pupumani 1)").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}
