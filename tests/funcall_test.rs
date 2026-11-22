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
fn funcall_calls_lambdas_and_builtins() {
    assert_eq!(eval_vm("(funcall (muhe (x) (celi x 1)) 2)"), "3");
    assert_eq!(eval_vm("(funcall celi 1 2)"), "3");
    assert_eq!(eval_vm("(funcall lawa (upa 1 2))"), "1");
    assert_eq!(
        eval_vm("(funcall (lawa (upa (muhe () 5) '())))"),
        "5"
    );
}

#[test]
fn funcall_works_on_global_functions_and_arguments() {
    let source = "(sada ((inc (muhe (x) (celi x 1)))))
      (funcall inc 4)";
    assert_eq!(eval_vm(source), "5");

    let source = "(zido ((apply1 (muhe (f x) (funcall f x))))
      (apply1 (muhe (y) (celi y 1)) 4))";
    assert_eq!(eval_vm(source), "5");
}

#[test]
fn funcall_tail_calls_reuse_the_frame() {
    let source = "(sada ((loop (muhe (f n acc)
        (ka (shato n 0) acc (funcall f f (lata n 1) (celi acc n)))))))
      (loop loop 5000 0)";
    assert_eq!(eval_vm(source), "12502500");
}

#[test]
fn funcall_evaluates_target_then_arguments() {
    let source = "(movo order '())
      (funcall (in (movo order (upa 'f order)) (muhe (x) x))
               (in (movo order (upa 'a order)) 1))
      order";
    assert_eq!(eval_vm(source), "(a f)");
}

#[test]
fn funcall_errors_are_clean() {
    let err = eval_vm_result("(funcall 1 2)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(funcall (muhe (x) x))").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
    let err = eval_vm_result("(funcall)").expect_err("expected target error");
    assert!(err.contains("funcall"), "unexpected: {err}");

    let args = std::iter::repeat("1").take(60).collect::<Vec<_>>().join(" ");
    let err = eval_vm_result(&format!("(funcall (muhe args args) {})", args))
        .expect_err("expected argument limit error");
    assert!(err.contains("54"), "unexpected: {err}");
}
