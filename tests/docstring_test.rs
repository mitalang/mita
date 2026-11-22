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
fn sada_and_lambda_docstrings() {
    let source = "(sada ((f (muhe (x) \"adds one\" (celi x 1)))))
      (function-doc f)";
    assert_eq!(eval_vm(source), "\"adds one\"");
    assert_eq!(
        eval_vm("(function-doc (muhe (x) \"identity\" x))"),
        "\"identity\""
    );
    assert_eq!(eval_vm("(function-doc (muhe (x) x))"), "nil");
}

#[test]
fn docstring_functions_still_work() {
    let source = "(sada ((f (muhe (x) \"adds one\" (celi x 1)))))
      (f 2)";
    assert_eq!(eval_vm(source), "3");
}

#[test]
fn multiple_body_forms_evaluate_in_order() {
    let source = "(movo seen 0)
      (celi ((muhe (x) (movo seen x) (celi x 1)) 2) seen)";
    assert_eq!(eval_vm(source), "5");
}

#[test]
fn multi_form_body_can_contain_internal_definitions() {
    let source = "((muhe (n)
        (sada ((f (muhe (x) (celi x 1)))))
        (f n)) 2)";
    assert_eq!(eval_vm(source), "3");
}

#[test]
fn a_lone_string_is_a_result_not_a_docstring() {
    let source = "(movo f (muhe () \"just a string\"))
      (celi (function-doc f) (f))";
    let err = eval_vm_result(source).expect_err("expected doc/string addition error");
    assert!(err.contains("type") || err.contains("number"), "unexpected: {err}");

    assert_eq!(eval_vm("((muhe () \"just a string\"))"), "\"just a string\"");
    assert_eq!(
        eval_vm("(movo f (muhe () \"just a string\")) (function-doc f)"),
        "nil"
    );
}

#[test]
fn function_metadata_queries() {
    assert_eq!(eval_vm("(function? (muhe () 1))"), "da");
    assert_eq!(eval_vm("(function? celi)"), "da");
    assert_eq!(eval_vm("(function? 1)"), "nye");
    assert_eq!(
        eval_vm("(function-name (muhe () 1))"),
        "lambda"
    );
    assert_eq!(
        eval_vm("(function-arity (muhe (x y) (celi x y)))"),
        "2"
    );
    assert_eq!(eval_vm("(function-name celi)"), "nil");
    assert_eq!(eval_vm("(function-arity celi)"), "nil");
}

#[test]
fn function_doc_errors_are_clean() {
    let err = eval_vm_result("(function-doc 1)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(function-doc)").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}
