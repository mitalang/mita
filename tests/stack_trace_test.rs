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

fn eval_top(source: &str) -> Result<String, String> {
    let mut vm = VM::new();
    register_all(&mut vm);
    let exprs = parse_all(source);
    let (func, globals) = Compiler::compile_toplevel(&exprs);
    for (name, value) in globals {
        vm.define_global(&name, value);
    }
    let closure = Rc::new(Closure {
        func: Rc::new(func),
        upvalues: Vec::new(),
    });
    match catch_unwind(AssertUnwindSafe(|| vm.run_top(closure))) {
        Ok(value) => Ok(format!("{}", value)),
        Err(payload) => {
            if let Some(err) = payload.downcast_ref::<mita::Error>() {
                Err(err.0.clone())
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
fn run_top_returns_values_without_a_trace() {
    assert_eq!(eval_top("(celi 20 22)").unwrap(), "42");
}

#[test]
fn stack_trace_contains_function_names() {
    let source = "(sada ((inner (muhe () (gusha unu 0))) \
                       (outer (muhe () (in (inner) 0))))) \
                  (outer)";
    let err = eval_top(source).expect_err("expected div0");
    assert!(err.contains("div 0"), "unexpected: {err}");
    assert!(err.contains("stack:"), "unexpected: {err}");
    assert!(err.contains("in inner (1:25)"), "unexpected: {err}");
    assert!(err.contains("in outer (1:61)"), "unexpected: {err}");
    assert!(
        err.contains("in __toplevel__ (1:76)"),
        "unexpected: {err}"
    );
}

#[test]
fn stack_trace_includes_top_level_for_direct_errors() {
    let err = eval_top("(gusha unu 0)").expect_err("expected div0");
    assert!(err.contains("stack:"), "unexpected: {err}");
    assert!(
        err.contains("in __toplevel__ (1:2)"),
        "unexpected: {err}"
    );
}
