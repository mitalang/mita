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
fn module_macro_expands_inside_its_module() {
    let source = "(tigasada m
        (samasada twice (x) `(celi ,x ,x))
        (sada ((f (muhe (n) (twice n))))))
      (m/f 5)";
    assert_eq!(eval_vm(source), "10");
}

#[test]
fn same_short_macro_name_does_not_collide() {
    let source = "(tigasada a
        (samasada tag () 1)
        (sada ((f (muhe () (tag))))))
      (tigasada b
        (samasada tag () 2)
        (sada ((f (muhe () (tag))))))
      (celi (a/f) (b/f))";
    assert_eq!(eval_vm(source), "3");
}

#[test]
fn qualified_module_macros_work_outside() {
    let source = "(tigasada m
        (samasada twice (x) `(celi ,x ,x)))
      (m/twice 3)";
    assert_eq!(eval_vm(source), "6");
}

#[test]
fn module_macros_are_not_visible_unqualified_outside() {
    let source = "(tigasada m
        (samasada twice (x) `(celi ,x ,x)))
      (twice 3)";
    let err = eval_vm_result(source).expect_err("expected undefined function");
    assert!(err.contains("undefined"), "unexpected: {err}");
}

#[test]
fn module_macros_do_not_leak_into_other_modules() {
    let source = "(tigasada a
        (samasada tag () 1))
      (tigasada b
        (sada ((f (muhe () (tag))))))
      (b/f)";
    let err = eval_vm_result(source).expect_err("expected undefined function");
    assert!(err.contains("undefined"), "unexpected: {err}");
}

#[test]
fn qualified_module_macros_work_inside_other_modules() {
    let source = "(tigasada a
        (samasada twice (x) `(celi ,x ,x)))
      (tigasada b
        (sada ((g (muhe (x) (a/twice x))))))
      (b/g 4)";
    assert_eq!(eval_vm(source), "8");
}

#[test]
fn global_macros_still_work_inside_modules() {
    let source = "(samasada twice (x) `(celi ,x ,x))
      (tigasada m
        (sada ((f (muhe (n) (twice n))))))
      (m/f 4)";
    assert_eq!(eval_vm(source), "8");
}
