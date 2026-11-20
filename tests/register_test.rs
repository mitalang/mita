use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use mita::compiler::Compiler;
use mita::vm::builtins::register_all;
use mita::vm::value::{Closure, Value};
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
fn sequential_forms_reuse_temporaries() {
    let mut source = String::from("(in");
    for _ in 0..200 {
        source.push_str(" 1");
    }
    source.push(')');
    assert_eq!(eval_vm(&source), "1");
}

#[test]
fn deeply_nested_expressions_fail_cleanly() {
    let mut source = String::from("1");
    for _ in 0..200 {
        source = format!("(celi 1 {})", source);
    }
    let err = eval_vm_result(&source).expect_err("expected register exhaustion");
    assert!(err.contains("registers"), "unexpected: {err}");
}

#[test]
fn odomu_functions_fit_in_the_register_file() {
    let source = std::fs::read_to_string("odomu.mita").unwrap();
    let (func, _) = Compiler::compile_toplevel(&parse_all(&source));
    for value in &func.const_pool {
        if let Value::Closure(closure) = value {
            assert!(
                closure.func.used_regs <= 63,
                "{} uses {} registers",
                closure.func.name,
                closure.func.used_regs
            );
        }
    }
}

#[test]
fn odomu_recursive_functions_run_after_reuse() {
    let odomu = std::fs::read_to_string("odomu.mita").unwrap();
    let source = format!(
        "{}\n(elekasi 'c '(a b c))",
        odomu
    );
    assert_eq!(eval_vm(&source), "2");

}
