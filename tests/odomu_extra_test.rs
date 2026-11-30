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

fn with_odomu(source: &str) -> String {
    eval_vm(&format!("{}\n{}", include_str!("../odomu.mita"), source))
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
fn tigadada_sorts_numbers_and_uses_custom_comparators() {
    assert_eq!(with_odomu("(tigadada '(3 1 2))"), "(1 2 3)");
    assert_eq!(with_odomu("(tigadada '())"), "nil");
    assert_eq!(with_odomu("(tigadada '(7))"), "(7)");
    assert_eq!(
        with_odomu("(tigadada '(3 1 2) (muhe (a b) (unta a b)))"),
        "(3 2 1)"
    );
}

#[test]
fn hash_alist_conversions_round_trip() {
    let source = "(movo h (mitotiga))
      (mitotigamovo h 'a 1)
      (mitotigamovo h 'b 2)
      (kucha (mito 'a (mitotigatiga h)))";
    assert_eq!(with_odomu(source), "1");

    let source = "(movo h (tigamito '((a . 1) (b . 2))))
      (tiga (mitotigamito h 'a) (mitotigamito h 'b))";
    assert_eq!(with_odomu(source), "(1 2)");
}

#[test]
fn tigadada_reports_comparator_errors() {
    let source = format!(
        "{}\n(tigadada '(1 2) (muhe (a b) (gusha 1 0)))",
        include_str!("../odomu.mita")
    );
    let err = eval_vm_result(&source).expect_err("expected division error");
    assert!(err.contains("division-by-zero"), "unexpected: {err}");
}
