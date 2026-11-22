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
fn values_builds_a_list() {
    assert_eq!(eval_vm("(values 1 2 3)"), "(1 2 3)");
    assert_eq!(eval_vm("(values)"), "nil");
    assert_eq!(eval_vm("(values 1)"), "(1)");
}

#[test]
fn zido_destructures_lists_and_dotted_pairs() {
    assert_eq!(
        eval_vm("(zido (((a b) (values 1 2))) (vector a b))"),
        "#(1 2)"
    );
    assert_eq!(
        eval_vm("(zido (((a . rest) (values 1 2 3))) (vector a rest))"),
        "#(1 (2 3))"
    );
    assert_eq!(
        eval_vm("(zido (((a (b c)) (values 1 (values 2 3)))) (vector a b c))"),
        "#(1 2 3)"
    );
    assert_eq!(
        eval_vm("(zido (((a b) (values 1))) (vector a b))"),
        "#(1 nil)"
    );
}

#[test]
fn destructured_bindings_are_shared_cells() {
    let source = "(zido (((a b) (values 1 2)))
      (zido ((f (muhe () (vector a b))))
        (in (movo a 9) (f))))";
    assert_eq!(eval_vm(source), "#(9 2)");
}

#[test]
fn invalid_patterns_are_clean_errors() {
    let err = eval_vm_result("(zido ((1 2)) 1)").expect_err("expected pattern error");
    assert!(err.contains("binding pattern"), "unexpected: {err}");
}
