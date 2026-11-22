use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;
use std::time::{Duration, Instant};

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
fn spawn_returns_child_exit_value() {
    assert_eq!(
        eval_vm(
            "(zido ((p (sys_spawn (muhe () 42)))) (sys_waitpid p))"
        ),
        "42"
    );
}

#[test]
fn spawned_tasks_run_in_parallel() {
    let start = Instant::now();
    let output = eval_vm(
        "(zido ((a (sys_spawn (muhe () (in (sys_sleep_ms 200) 1))))
                (b (sys_spawn (muhe () (in (sys_sleep_ms 200) 2))))
                (c (sys_spawn (muhe () (in (sys_sleep_ms 200) 3)))))
          (vector (sys_waitpid a) (sys_waitpid b) (sys_waitpid c)))",
    );
    let elapsed = start.elapsed();
    assert_eq!(output, "#(1 2 3)");
    assert!(
        elapsed < Duration::from_millis(550),
        "tasks took {:?}, expected parallel execution",
        elapsed
    );
}

#[test]
fn waitpid_reports_signaled_or_missing_children() {
    assert_eq!(eval_vm("(sys_waitpid 999999999)"), "-1");
}

#[test]
fn spawn_errors_are_clean() {
    let err = eval_vm_result("(sys_spawn)").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
    let err = eval_vm_result("(sys_waitpid)").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");

    let mut vm = VM::new();
    register_all(&mut vm);
    vm.sandboxed = true;
    let (func, globals) = Compiler::compile_toplevel(&parse_all(
        "(sys_spawn (muhe () 1))",
    ));
    for (name, value) in globals {
        vm.define_global(&name, value);
    }
    let closure = Rc::new(Closure {
        func: Rc::new(func),
        upvalues: Vec::new(),
    });
    let result = catch_unwind(AssertUnwindSafe(|| vm.run(closure)));
    let payload = result.expect_err("expected sandbox error");
    let err = payload
        .downcast_ref::<mita::vm::error::RuntimeError>()
        .expect("runtime error");
    assert_eq!(err.kind, "sandbox");
}
