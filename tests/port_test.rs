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
fn fresh_port_is_empty_and_prints_as_a_port() {
    assert_eq!(eval_vm("(get-output-string (open-output-string))"), "\"\"");
    assert_eq!(eval_vm("(open-output-string)"), "#<output-string>");
    assert_eq!(eval_vm("(port? (open-output-string))"), "da");
    assert_eq!(eval_vm("(port? '())"), "nye");
}

#[test]
fn write_to_uses_machine_readable_output() {
    assert_eq!(
        eval_vm("(movo p (open-output-string)) (write-to p 1 2) (get-output-string p)"),
        "\"1 2\""
    );
    assert_eq!(
        eval_vm("(movo p (open-output-string)) (write-to p \"x\") (get-output-string p)"),
        "\"\\\"x\\\"\""
    );
    assert_eq!(
        eval_vm("(movo p (open-output-string)) (write-to p #\\a) (get-output-string p)"),
        "\"#\\\\a\""
    );
}

#[test]
fn display_to_uses_human_readable_output() {
    assert_eq!(
        eval_vm(
            "(movo p (open-output-string)) (display-to p \"x\" #\\a 1) (get-output-string p)"
        ),
        "\"x a 1\""
    );
}

#[test]
fn write_string_appends_raw_text() {
    assert_eq!(
        eval_vm(
            "(movo p (open-output-string)) (write-string p \"raw\") (write-string p \"!\") (get-output-string p)"
        ),
        "\"raw!\""
    );
}

#[test]
fn ports_are_independent_and_identity_compared() {
    let source = "(movo a (open-output-string))
      (movo b (open-output-string))
      (write-string a \"a\")
      (write-string b \"b\")
      (celi (string_length (get-output-string a))
            (string_length (get-output-string b)))";
    assert_eq!(eval_vm(source), "2");
    assert_eq!(
        eval_vm("(movo p (open-output-string)) (shato p p)"),
        "da"
    );
    assert_eq!(
        eval_vm("(shato (open-output-string) (open-output-string))"),
        "nye"
    );
}

#[test]
fn closed_ports_reject_writes_but_keep_their_text() {
    let err = eval_vm_result(
        "(movo p (open-output-string)) (write-string p \"x\") (close-port p) (write-to p 1)",
    )
    .expect_err("expected closed port error");
    assert!(err.contains("port"), "unexpected: {err}");

    let source = "(movo p (open-output-string))
      (write-string p \"x\")
      (close-port p)
      (get-output-string p)";
    assert_eq!(eval_vm(source), "\"x\"");
    assert_eq!(
        eval_vm("(movo p (open-output-string)) (close-port p) p"),
        "#<output-string closed>"
    );
}

#[test]
fn port_errors_are_clean() {
    let err = eval_vm_result("(write-to 1 2)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(write-string (open-output-string) 1)")
        .expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(get-output-string 1)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(write-string (open-output-string))")
        .expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}
