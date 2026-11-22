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
fn read_atoms_and_literals() {
    assert_eq!(eval_vm("(read \"42\")"), "42");
    assert_eq!(eval_vm("(read \"1.5\")"), "1.5");
    assert_eq!(eval_vm("(read \"foo\")"), "foo");
    assert_eq!(eval_vm("(read \"da\")"), "da");
    assert_eq!(eval_vm("(read \"nye\")"), "nye");
    assert_eq!(eval_vm("(read \"nil\")"), "nil");
    assert_eq!(eval_vm("(read \"unu\")"), "1");
}

#[test]
fn read_strings_and_chars() {
    assert_eq!(eval_vm("(read \"\\\"hi\\\"\")"), "\"hi\"");
    assert_eq!(eval_vm("(read \"#\\\\a\")"), "#\\a");
    assert_eq!(
        eval_vm("(read \"#\\\\space\")"),
        "#\\space"
    );
}

#[test]
fn read_lists_dotted_pairs_and_quotes() {
    assert_eq!(eval_vm("(read \"(1 2 3)\")"), "(1 2 3)");
    assert_eq!(eval_vm("(read \"(1 . 2)\")"), "(1 . 2)");
    assert_eq!(eval_vm("(read \"'foo\")"), "foo");
    assert_eq!(eval_vm("(read \"'(1 2)\")"), "(1 2)");
    assert_eq!(eval_vm("(read \"()\")"), "nil");
}

#[test]
fn read_empty_input_and_trailing_data() {
    assert_eq!(eval_vm("(read \"\")"), "nil");
    assert_eq!(eval_vm("(read \"  ; comment\\n\")"), "nil");
    assert_eq!(eval_vm("(read \"42 99\")"), "42");
}

#[test]
fn read_errors_are_clean() {
    let err = eval_vm_result("(read \"(1 2\")").expect_err("expected read error");
    assert!(err.contains("read"), "unexpected: {err}");
    let err = eval_vm_result("(read 1)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(read)").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}
