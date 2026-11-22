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
fn internal_definitions_are_local_to_the_in_body() {
    let source = "(zido ((x 2))
      (in (sada ((double (muhe (y) (kuzi y 2)))))
          (double x)))";
    assert_eq!(eval_vm(source), "4");
}

#[test]
fn internal_definitions_can_recurse() {
    let source = "(zido ((n 5))
      (in (sada ((fact (muhe (n)
                  (ka (shato n 0) 1 (kuzi n (fact (lata n 1))))))))
          (fact n)))";
    assert_eq!(eval_vm(source), "120");
}

#[test]
fn internal_definitions_can_mutually_recurse() {
    let source = "(in (sada (
        (myeven (muhe (n) (ka (shato n 0) da (myodd (lata n 1)))))
        (myodd (muhe (n) (ka (shato n 0) nye (myeven (lata n 1)))))))
      (myeven 10))";
    assert_eq!(eval_vm(source), "da");
}

#[test]
fn internal_definitions_capture_outer_cells() {
    let source = "(zido ((x 10))
      (in (sada ((addx (muhe (y) (celi x y)))))
          (addx 5)))";
    assert_eq!(eval_vm(source), "15");
}

#[test]
fn internal_definitions_see_prior_side_effects() {
    let source = "(zido ((x 1))
      (in (movo x (celi x 1))
          (sada ((f (muhe () x))))
          (f)))";
    assert_eq!(eval_vm(source), "2");
}

#[test]
fn internal_definitions_do_not_leak_outside() {
    let source = "(movo x 100)
      (in (sada ((x (muhe () 1)))) (x))
      x";
    assert_eq!(eval_vm(source), "100");

    let source = "(movo seen (in (sada ((f (muhe () 2)))) (f)))
      (platasi (muhe (e) seen) (f))";
    assert_eq!(eval_vm(source), "2");
}

#[test]
fn definition_only_block_returns_nil() {
    assert_eq!(
        eval_vm("(in (sada ((unused (muhe () 1)))))"),
        "nil"
    );
}

#[test]
fn bare_sada_inside_a_body_is_a_clean_error() {
    let err = eval_vm_result("((muhe () (sada ((f (muhe () 1))))))")
        .expect_err("expected internal define error");
    assert!(err.contains("sada"), "unexpected: {err}");
    assert!(err.contains("internal definition"), "unexpected: {err}");
}
