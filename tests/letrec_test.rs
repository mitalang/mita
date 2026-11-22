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
fn letrec_factorial() {
    let source = "(zidokuzi ((fact (muhe (n)
        (ka (shato n 0) 1 (kuzi n (fact (lata n 1)))))))
      (fact 5))";
    assert_eq!(eval_vm(source), "120");
}

#[test]
fn letrec_mutual_recursion() {
    let source = "(zidokuzi (
        (myeven (muhe (n) (ka (shato n 0) da (myodd (lata n 1)))))
        (myodd (muhe (n) (ka (shato n 0) nye (myeven (lata n 1))))))
      (myeven 10))";
    assert_eq!(eval_vm(source), "da");
}

#[test]
fn letrec_init_order_and_forward_references() {
    assert_eq!(eval_vm("(zidokuzi ((a 1) (b (celi a 1))) b)"), "2");
    let source = "(zidokuzi (
        (f (muhe (x) (g x)))
        (g (muhe (x) (celi x 1))))
      (f 4))";
    assert_eq!(eval_vm(source), "5");
}

#[test]
fn named_let_sums_and_tail_calls() {
    let sum = "(zido loop ((i 5) (acc 0))
        (ka (shato i 0) acc (loop (lata i 1) (celi acc i))))";
    assert_eq!(eval_vm(sum), "15");

    let long = "(zido loop ((i 5000) (acc 0))
        (ka (shato i 0) acc (loop (lata i 1) (celi acc 1))))";
    assert_eq!(eval_vm(long), "5000");
}

#[test]
fn named_let_zero_bindings_and_outer_capture() {
    assert_eq!(eval_vm("(zido loop () 7)"), "7");
    assert_eq!(
        eval_vm("(zido ((x 10)) (zido loop ((i 2)) (celi x i)))"),
        "12"
    );
}

#[test]
fn letrec_captures_recursive_cells() {
    let source = "(zido ((counter
        (zidokuzi ((n 0)
                 (inc (muhe () (in (movo n (celi n 1)) n))))
          inc)))
      (in (counter) (counter)))";
    assert_eq!(eval_vm(source), "2");
}

#[test]
fn letrec_undefined_name_is_a_clean_error() {
    let err = eval_vm_result("(zidokuzi ((a missing)) a)").expect_err("expected undefined error");
    assert!(
        err.contains("undefined") || err.contains("variable"),
        "unexpected: {err}"
    );
}
