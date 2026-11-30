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
fn call_with_values_passes_multiple_results() {
    assert_eq!(
        eval_vm("(call-with-values (muhe () (values 1 2)) (muhe (a b) (celi a b)))"),
        "3"
    );
    assert_eq!(
        eval_vm("(call-with-values (muhe () (values 7)) (muhe (a) a))"),
        "7"
    );
    assert_eq!(
        eval_vm("(call-with-values (muhe () (values)) (muhe () 42))"),
        "42"
    );
}

#[test]
fn values_convert_to_and_from_lists() {
    assert_eq!(
        eval_vm("(values->list (values 1 2 3))"),
        "(1 2 3)"
    );
    assert_eq!(
        eval_vm("(call-with-values (muhe () (list->values '(4 5))) (muhe (a b) (celi a b)))"),
        "9"
    );
    assert_eq!(eval_vm("(values? (values 1 2))"), "da");
    assert_eq!(eval_vm("(values? 1)"), "nye");
}

#[test]
fn values_have_a_distinct_representation() {
    assert_eq!(eval_vm("(values 1 2)"), "#<values 1 2>");
}

#[test]
fn values_compare_structurally() {
    assert_eq!(eval_vm("(shato (values 1 2) (values 1 2))"), "da");
    assert_eq!(eval_vm("(shato (values 1 2) (values 1 3))"), "nye");
}

#[test]
fn values_are_not_single_numbers() {
    let err = eval_vm_result("(celi (values 1 2) 1)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
}

#[test]
fn zidotiga_binds_values_in_parallel() {
    let source = format!(
        "{}\n(zido ((a 9)) \
          (zidotiga (((a) (muhe () (values 1))) \
                     ((b) (muhe () (values a)))) \
            (tiga a b)))",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "(1 9)");
}

#[test]
fn zidotigakucha_binds_values_sequentially() {
    let source = format!(
        "{}\n(zido ((a 9)) \
          (zidotigakucha (((a) (muhe () (values 1))) \
                          ((b) (muhe () (values a)))) \
            (tiga a b)))",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "(1 1)");
}

#[test]
fn zidotiga_supports_rest_formals() {
    let source = format!(
        "{}\n(zidotiga (((a . rest) (muhe () (values 1 2 3)))) \
          (tiga a rest))",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "(1 (2 3))");
}

#[test]
fn sadatiga_defines_multiple_globals() {
    let source = format!(
        "{}\n(sadatiga (a b) (muhe () (values 4 5))) (celi a b)",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "9");
}
