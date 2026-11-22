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
fn numeric_case_and_multiple_datums() {
    assert_eq!(
        eval_vm("(dalasi 2 ((1) 'one) ((2 3) 'two-or-three) (else 'other))"),
        "two-or-three"
    );
    assert_eq!(
        eval_vm("(dalasi 3 ((1) 'one) ((2 3) 'two-or-three) (else 'other))"),
        "two-or-three"
    );
    assert_eq!(
        eval_vm("(dalasi 9 ((1) 'one) ((2 3) 'two-or-three) (else 'other))"),
        "other"
    );
}

#[test]
fn case_works_for_atom_types() {
    assert_eq!(eval_vm("(dalasi \"b\" ((\"a\") 1) ((\"b\") 2) (else 3))"), "2");
    assert_eq!(eval_vm("(dalasi #\\a ((#\\a) 'a) ((#\\b) 'b))"), "a");
    assert_eq!(eval_vm("(dalasi 'foo ((foo) 1) (else 2))"), "1");
    assert_eq!(eval_vm("(dalasi da ((da) 1) ((nye) 2))"), "1");
    assert_eq!(eval_vm("(dalasi nil ((nil) 1) (else 2))"), "1");
    assert_eq!(eval_vm("(dalasi 1.5 ((1.5) 'float) (else 'other))"), "float");
}

#[test]
fn case_else_forms_and_no_match() {
    assert_eq!(eval_vm("(dalasi 9 ((1) 'one) 'fallback)"), "fallback");
    assert_eq!(eval_vm("(dalasi 9 ((1) 'one) (else 'other))"), "other");
    assert_eq!(eval_vm("(dalasi 9 ((1) 'one) ((2) 'two))"), "nil");
}

#[test]
fn case_evaluates_key_once() {
    let source = "(movo n 0)
      (dalasi (in (movo n (celi n 1)) n)
        ((1) 'one)
        (else 'other))
      n";
    assert_eq!(eval_vm(source), "1");
}

#[test]
fn case_clause_bodies_can_use_locals_and_functions() {
    let source = "(sada ((twice (muhe (x) (kuzi x 2)))))
      (zido ((k 2))
        (dalasi k
          ((1) 10)
          ((2) (twice k))
          (else 0)))";
    assert_eq!(eval_vm(source), "4");
}

#[test]
fn case_keeps_clean_runtime_errors() {
    let err = eval_vm_result("(dalasi (gusha 1 0) ((1) 1) (else 2))")
        .expect_err("expected division error");
    assert!(err.contains("division-by-zero"), "unexpected: {err}");
}
