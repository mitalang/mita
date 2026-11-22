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

#[test]
fn loop_benchmark_stays_under_the_regression_threshold() {
    let source = "(movo i 0)
      (movo start (sys_unix_time_ms))
      (domusi (aba i 100000) (movo i (celi i 1)))
      (movo elapsed (lata (sys_unix_time_ms) start))
      (vector i elapsed)";
    let result = eval_vm(source);
    let result = result.trim_start_matches("#(").trim_end_matches(')');
    let parts: Vec<&str> = result.split_whitespace().collect();
    assert_eq!(parts[0], "100000", "benchmark result: {result}");
    let elapsed: i64 = parts[1].parse().unwrap();
    assert!(
        elapsed < 30_000,
        "loop benchmark took {} ms (threshold 30000)",
        elapsed
    );
}

#[test]
fn recursive_benchmark_stays_under_the_regression_threshold() {
    let source = "(movo start (sys_unix_time_ms))
      (sada ((fib (muhe (n)
        (ka (aba n du) n (celi (fib (lata n unu)) (fib (lata n du))))))))
      (movo value (fib 20))
      (movo elapsed (lata (sys_unix_time_ms) start))
      (vector value elapsed)";
    let result = eval_vm(source);
    let result = result.trim_start_matches("#(").trim_end_matches(')');
    let parts: Vec<&str> = result.split_whitespace().collect();
    assert_eq!(parts[0], "6765", "benchmark result: {result}");
    let elapsed: i64 = parts[1].parse().unwrap();
    assert!(
        elapsed < 30_000,
        "recursive benchmark took {} ms (threshold 30000)",
        elapsed
    );
}
