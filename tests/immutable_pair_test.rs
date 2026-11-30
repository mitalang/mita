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
fn cons_pairs_are_value_compared_and_immutable() {
    assert_eq!(eval_vm("(shato (upa 1 2) (upa 1 2))"), "da");
    assert_eq!(eval_vm("(shato (upa 1 2) (upa 1 3))"), "nye");
    for source in ["(set-car! (upa 1 2) 9)", "(set-cdr! (upa 1 2) 9)"] {
        let err = eval_vm_result(source).expect_err("expected undefined mutator");
        assert!(err.contains("undefined"), "source: {source}, unexpected: {err}");
    }
}

#[test]
fn mutable_state_uses_vectors_structs_or_hashes() {
    assert_eq!(
        eval_vm("(movo v (vector 1 2)) (vector-set! v 0 9) v"),
        "#(9 2)"
    );
    assert_eq!(
        eval_vm("(movo s (make-struct 'box 1)) (struct-set! s 0 9) s"),
        "#<box 9>"
    );
    assert_eq!(
        eval_vm("(movo h (mitotiga)) (mitotigamovo h 'a 1) (mitotigamito h 'a)"),
        "1"
    );
}
