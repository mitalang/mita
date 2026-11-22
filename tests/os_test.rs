use std::io::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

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

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn tempdir() -> PathBuf {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "mita-os-{}-{}-{}",
        std::process::id(),
        n,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn environment_set_get_unset() {
    let name = format!(
        "MITA_TEST_ENV_{}_{}",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    let set = format!(
        "(sys_setenv \"{}\" \"abc\") (sys_getenv \"{}\")",
        name, name
    );
    assert_eq!(eval_vm(&set), "\"abc\"");

    let unset = format!(
        "(sys_unsetenv \"{}\") (sys_getenv \"{}\")",
        name, name
    );
    assert_eq!(eval_vm(&unset), "nil");

    assert_eq!(eval_vm("(sys_getenv \"MITA_TEST_DEFINITELY_MISSING\")"), "nil");
}

#[test]
fn system_returns_exit_status() {
    assert_eq!(eval_vm("(sys_system \"exit 0\")"), "0");
    assert_eq!(eval_vm("(sys_system \"exit 7\")"), "7");
}

#[test]
fn os_errors_are_clean() {
    for source in [
        "(sys_getenv 1)",
        "(sys_setenv 1 \"x\")",
        "(sys_system 1)",
    ] {
        let err = eval_vm_result(source).expect_err("expected type error");
        assert!(err.contains("type"), "source: {source}, unexpected: {err}");
    }
    let err = eval_vm_result("(sys_setenv \"x\")").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}

#[test]
fn stdin_read_line_from_a_program() {
    let dir = tempdir();
    let path = dir.join("stdin.mita");
    std::fs::write(&path, "(sys_stdin_read_line)").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_mita"))
        .arg(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"hello world\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "mita failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        stdout.contains("\"hello world\""),
        "stdout: {stdout}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn time_builtins_report_utc_and_epoch_values() {
    let seconds = eval_vm("(sys_unix_time)");
    assert!(
        seconds.parse::<i64>().unwrap() > 1_700_000_000,
        "timestamp: {seconds}"
    );
    let millis = eval_vm("(sys_unix_time_ms)");
    assert!(
        millis.parse::<i64>().unwrap() > 1_700_000_000_000,
        "timestamp: {millis}"
    );

    let parts = eval_vm("(sys_utc_time)");
    assert!(parts.starts_with("#("), "parts: {parts}");
    assert_eq!(parts.matches(' ').count(), 5, "parts: {parts}");
    let year: i64 = parts
        .trim_start_matches("#(")
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(year >= 2024, "year: {year}");
}

#[test]
fn sleep_and_time_errors_are_clean() {
    let before = eval_vm("(sys_unix_time_ms)")
        .parse::<i64>()
        .unwrap();
    assert_eq!(eval_vm("(sys_sleep_ms 5)"), "nil");
    let after = eval_vm("(sys_unix_time_ms)")
        .parse::<i64>()
        .unwrap();
    assert!(after >= before, "before: {before}, after: {after}");

    let err = eval_vm_result("(sys_sleep_ms (lata 1))").expect_err("expected range error");
    assert!(err.contains("range"), "unexpected: {err}");
    let err = eval_vm_result("(sys_sleep_ms 1.5)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(sys_unix_time 1)").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}
