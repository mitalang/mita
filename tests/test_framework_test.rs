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

fn with_libs(source: &str) -> String {
    eval_vm(&format!(
        "{}\n{}\n{}",
        include_str!("../odomu.mita"),
        include_str!("../odomu/test.mita"),
        source
    ))
}

#[test]
fn dadasada_counts_passes_and_failures() {
    let source = "(dadasada (tiga
      (muhe () (mitodada 1 1))
      (muhe () (mitodada 1 2))
      (muhe () (mitodada 3 3))))";
    assert_eq!(with_libs(source), "(2 . 1)");

    let source = "(dadasada (tiga
      (muhe () (mitodada 'a 'a))
      (muhe () (mitodada \"x\" \"x\"))))";
    assert_eq!(with_libs(source), "(2 . 0)");

    assert_eq!(with_libs("(dadasada '())"), "(0 . 0)");
}

#[test]
fn assertion_failure_exposes_a_readable_value() {
    let source = "(platasi (muhe (e) (lawa e)) (mitodada 1 2))";
    assert_eq!(with_libs(source), "assertion-failed");
}

#[test]
fn dadasada_counts_runtime_errors_as_failures() {
    let source = "(dadasada (tiga
      (muhe () (gusha 1 0))
      (muhe () (mitodada 1 1))))";
    assert_eq!(with_libs(source), "(1 . 1)");
}
