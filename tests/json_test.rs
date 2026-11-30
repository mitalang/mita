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
fn json_parse_primitives_arrays_and_objects() {
    assert_eq!(eval_vm("(shato (json-parse \"null\") nil)"), "da");
    assert_eq!(eval_vm("(shato (json-parse \"true\") da)"), "da");
    assert_eq!(eval_vm("(shato (json-parse \"false\") nye)"), "da");
    assert_eq!(eval_vm("(json-parse \"42\")"), "42");
    assert_eq!(eval_vm("(json-parse \"-1.5\")"), "-1.5");
    assert_eq!(eval_vm("(json-parse \"[1,2,3]\")"), "#(1 2 3)");
    assert_eq!(
        eval_vm(r#"(mitotigamito (json-parse "{\"a\":1}") "a")"#),
        "1"
    );
}

#[test]
fn json_parse_handles_escapes_and_unicode() {
    assert_eq!(
        eval_vm(r#"(shato (json-parse "\"x\\u00e9\"") "xé")"#),
        "da"
    );
    assert_eq!(
        eval_vm(r#"(shato (string_length (json-parse "\"a\\nb\"")) 3)"#),
        "da"
    );
    assert_eq!(
        eval_vm(r#"(shato (string_ref (json-parse "\"a\\nb\"") 1) #\newline)"#),
        "da"
    );
    assert_eq!(
        eval_vm(r#"(shato (json-parse "\"\\uD83D\\uDE00\"") "😀")"#),
        "da"
    );
}

#[test]
fn json_stringify_round_trips_structures() {
    let source = r#"(movo v (json-parse "{\"a\":[1,2],\"b\":\"x\"}"))
      (movo v2 (json-parse (json-stringify v)))
      (shato (mitotigamito v2 "a") (json-parse "[1,2]"))"#;
    assert_eq!(eval_vm(source), "da");

    assert_eq!(eval_vm(r#"(shato (json-stringify '(1 2)) "[1,2]")"#), "da");
    assert_eq!(eval_vm("(shato (json-stringify 42) \"42\")"), "da");
    assert_eq!(eval_vm("(shato (json-stringify da) \"true\")"), "da");
}

#[test]
fn json_errors_are_clean() {
    for source in [
        "(json-parse \"{\")",
        "(json-parse \"1 2\")",
        "(json-parse 1)",
        "(json-stringify (upa 1 2))",
        "(json-stringify (make-struct 'x 1))",
        "(json-stringify (expt (lata 0 1) 0.5))",
    ] {
        let err = eval_vm_result(source).expect_err("expected json error");
        assert!(
            err.contains("json") || err.contains("type"),
            "source: {source}, unexpected: {err}"
        );
    }
    let err = eval_vm_result("(json-parse)").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}
