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
fn incremental_marking_keeps_new_allocations_alive() {
    let source = "(movo v (vector 1 2))
      (movo started (pupumovo))
      (movo remaining (pupueleka 100))
      (movo w (vector 3 4))
      (vector-set! w 0 5)
      (movo finished (pupusada))
      (vector (aba 0 started) (aba 0 remaining)
              (vector-ref w 0) (vector-ref v 0))";
    assert_eq!(eval_vm(source), "#(da da 5 1)");
}

#[test]
fn new_cycles_survive_until_the_next_collection() {
    let source = "(pupumovo)
      (movo c (vector 0))
      (vector-set! c 0 c)
      (movo c 0)
      (movo first (pupusada))
      (movo second (pupu))
      (vector (aba 0 first) (aba 0 second))";
    assert_eq!(eval_vm(source), "#(nye da)");
}

#[test]
fn incremental_api_errors_are_clean() {
    let err = eval_vm_result("(pupueleka (lata 1))").expect_err("expected range error");
    assert!(err.contains("range"), "unexpected: {err}");
    let err = eval_vm_result("(pupueleka 1.5)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(pupumovo 1)").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}
