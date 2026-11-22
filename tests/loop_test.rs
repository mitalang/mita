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
fn top_level_while_sum() {
    let source = "(movo i 0)
      (movo acc 0)
      (domusi (aba i 5) (in (movo acc (celi acc i)) (movo i (celi i 1))))
      acc";
    assert_eq!(eval_vm(source), "10");
}

#[test]
fn while_false_returns_nil_without_running() {
    assert_eq!(eval_vm("(domusi nye 1)"), "nil");
    assert_eq!(eval_vm("(domusi 3 1)"), "nil");
    assert_eq!(eval_vm("(domusi \"x\" 1)"), "nil");
}

#[test]
fn while_uses_enclosing_zido_cells() {
    let source = "(zido ((i 0) (acc 0))
      (in (domusi (aba i 3)
            (in (movo acc (celi acc 1))
                (movo i (celi i 1))))
          acc))";
    assert_eq!(eval_vm(source), "3");
}

#[test]
fn nested_while_loops() {
    let source = "(zido ((i 0) (total 0))
      (in (domusi (aba i 3)
            (in (zido ((j 0))
                  (domusi (aba j 2)
                    (in (movo total (celi total 1))
                        (movo j (celi j 1)))))
                (movo i (celi i 1))))
          total))";
    assert_eq!(eval_vm(source), "6");
}

#[test]
fn while_body_can_raise_clean_errors() {
    let err = eval_vm_result("(domusi da (gusha 1 0))").expect_err("expected division error");
    assert!(err.contains("division-by-zero"), "unexpected: {err}");
}
