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
fn barrier_keeps_objects_created_during_background_marking() {
    let source = "(movo v (vector 0))
      (pupudomu)
      (movo w (vector 3 4))
      (vector-set! v 0 w)
      (movo pair (upa w '()))
      (pupusada)
      (vector (vector-ref (lawa pair) 0) (vector-ref v 0))";
    assert_eq!(eval_vm(source), "#(3 #(3 4))");
}

#[test]
fn barriers_keep_closures_and_cells_from_background_marking() {
    let source = "(pupudomu)
      (movo f (muhe () (vector 9)))
      (movo v (f))
      (movo c (zido ((x (vector 1))) x))
      (pupusada)
      (vector (vector-ref v 0) (vector-ref c 0))";
    assert_eq!(eval_vm(source), "#(9 1)");
}

#[test]
fn background_mode_still_collects_garbage() {
    let source = "(pupudomu)
      (movo c (vector 0))
      (vector-set! c 0 c)
      (movo c 0)
      (pupusada)
      (movo cleared (pupu))
      (aba 0 cleared)";
    assert_eq!(eval_vm(source), "da");
}

#[test]
fn concurrent_api_errors_are_clean() {
    assert_eq!(eval_vm("(pupusada)"), "0");
    let err = eval_vm_result("(pupudomu 1)").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}
