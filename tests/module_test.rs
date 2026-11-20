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
                Err(err.to_string())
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

const MATH: &str = "(module math
  (sada ((add (muhe (a b) (celi a b)))))
  (movo pi 3))";

#[test]
fn module_defines_qualified_functions_and_values() {
    assert_eq!(eval_vm(&format!("{}\n(math/add 2 3)", MATH)), "5");
    assert_eq!(eval_vm(&format!("{}\nmath/pi", MATH)), "3");
}

#[test]
fn module_internal_calls_resolve_to_the_module() {
    let source = "(module m
      (sada ((double (muhe (x) (celi x x)))
             (quad (muhe (x) (double (double x)))))))
      (m/quad 2)";
    assert_eq!(eval_vm(source), "8");
}

#[test]
fn module_mutual_recursion_works() {
    let source = "(module m
      (sada ((myeven (muhe (n) (ka (shato n 0) da (myodd (lata n 1)))))
             (myodd (muhe (n) (ka (shato n 0) nye (myeven (lata n 1))))))))
      (m/myeven 10)";
    assert_eq!(eval_vm(source), "da");
}

#[test]
fn modules_do_not_collide_on_same_names() {
    let source = "(module a (sada ((f (muhe () 1)))))
                  (module b (sada ((f (muhe () 2)))))
                  (celi (a/f) (b/f))";
    assert_eq!(eval_vm(source), "3");
}

#[test]
fn module_globals_can_be_mutated_from_module_functions() {
    let source = "(module m
      (movo n 0)
      (sada ((inc (muhe () (movo n (celi n unu)))))))
      (m/inc) (m/inc) m/n";
    assert_eq!(eval_vm(source), "2");
}

#[test]
fn modules_can_call_other_modules_by_qualified_name() {
    let source = "(module a (sada ((f (muhe (x) (celi x 1))))))
                  (module b (sada ((g (muhe (x) (a/f x))))))
                  (b/g 4)";
    assert_eq!(eval_vm(source), "5");
}

#[test]
fn unqualified_module_names_are_not_globally_visible() {
    let err = eval_vm_result("(module m (sada ((f (muhe () 1))))) (f)")
        .expect_err("expected undefined function");
    assert!(err.contains("undefined function"), "unexpected: {err}");
}

#[test]
fn nested_modules_are_rejected() {
    let err = eval_vm_result("(module outer (module inner (sada ((f (muhe () 1))))))")
        .expect_err("expected nested module error");
    assert!(err.contains("nested modules"), "unexpected: {err}");
}
