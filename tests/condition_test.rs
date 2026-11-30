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

fn new_vm() -> VM {
    let mut vm = VM::new();
    register_all(&mut vm);
    vm
}

fn run_exprs(vm: &mut VM, exprs: &[Rc<Expr>]) -> String {
    let (func, globals) = Compiler::compile_toplevel(exprs);
    for (name, value) in globals {
        vm.define_global(&name, value);
    }
    let closure = Rc::new(Closure {
        func: Rc::new(func),
        upvalues: Vec::new(),
    });
    format!("{}", vm.run(closure))
}

fn eval_vm(source: &str) -> String {
    let mut vm = new_vm();
    run_exprs(&mut vm, &parse_all(source))
}

fn eval_vm_result(source: &str) -> Result<String, String> {
    match catch_unwind(AssertUnwindSafe(|| eval_vm(source))) {
        Ok(value) => Ok(value),
        Err(payload) => {
            if let Some(err) = payload.downcast_ref::<mita::Error>() {
                Err(err.0.clone())
            } else if payload
                .downcast_ref::<mita::vm::error::MitaRaise>()
                .is_some()
            {
                Err(mita::vm::error::take_raise_value()
                    .map(|value| format!("{}", value))
                    .unwrap_or_else(|| "uncaught upano".to_string()))
            } else if let Some(err) = payload.downcast_ref::<mita::vm::error::RuntimeError>() {
                Err(err.to_string())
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
fn guard_returns_body_value_on_success() {
    assert_eq!(eval_vm("(platasi (muhe (e) 99) 42)"), "42");
}

#[test]
fn guard_catches_raise_value() {
    assert_eq!(eval_vm("(platasi (muhe (e) e) (upano 42))"), "42");
}

#[test]
fn guard_catches_symbol_and_list_values() {
    assert_eq!(eval_vm("(platasi (muhe (e) e) (upano 'boom))"), "boom");
    assert_eq!(
        eval_vm("(platasi (muhe (e) e) (upano (upa 1 (upa 2 '()))))"),
        "(1 2)"
    );
}

#[test]
fn guard_catches_builtin_error() {
    assert_eq!(eval_vm("(platasi (muhe (e) 99) (gusha unu 0))"), "99");
}

#[test]
fn guard_catches_undefined_variable_and_arity() {
    assert_eq!(eval_vm("(platasi (muhe (e) 1) no_such_variable)"), "1");
    let arity = "(sada ((f (muhe (x y) (celi x y))))) \
                (platasi (muhe (e) 2) (f 1))";
    assert_eq!(eval_vm(arity), "2");
}

#[test]
fn guard_handler_captures_locals() {
    assert_eq!(
        eval_vm("(zido ((n 10)) (platasi (muhe (e) (celi e n)) (upano 5)))"),
        "15"
    );
}

#[test]
fn guard_preserves_caller_locals() {
    assert_eq!(
        eval_vm("(zido ((n 7)) (in (platasi (muhe (e) 0) (upano 1)) n))"),
        "7"
    );
}

#[test]
fn nested_guards_work() {
    let source = "(platasi (muhe (e) (celi e 1)) \
                  (platasi (muhe (e) (upano e)) (upano 41)))";
    assert_eq!(eval_vm(source), "42");
}

#[test]
fn guard_body_can_use_tail_calls() {
    let source = "(sada ((loop (muhe (n) (ka (shato n 0) 0 (loop (lata n 1))))))) \
                  (platasi (muhe (e) 99) (loop 100))";
    assert_eq!(eval_vm(source), "0");
}

#[test]
fn guard_does_not_call_handler_on_success() {
    let source = "(movo n 0) \
                  (sada ((bump (muhe () (in (movo n (celi n unu)) 99))))) \
                  (in (platasi (muhe (e) (bump)) 42) n)";
    assert_eq!(eval_vm(source), "0");
}

#[test]
fn guard_handler_can_receive_a_closure() {
    let source = "(zido ((f (muhe (x) (celi x 1)))) \
                  (platasi (muhe (e) (e 41)) (upano f)))";
    assert_eq!(eval_vm(source), "42");
}

#[test]
fn guard_handler_error_propagates() {
    let err = eval_vm_result("(platasi (muhe (e) (upano 9)) (upano 1))")
        .expect_err("handler error should propagate");
    assert_eq!(err, "9");
}

#[test]
fn guard_requires_a_closure_handler() {
    let err = eval_vm_result("(platasi 42 1)").expect_err("expected handler type error");
    assert!(err.contains("handler"), "unexpected: {err}");
}

#[test]
fn unwind_protect_runs_cleanup_on_success() {
    let source = "(movo n 0) \
                  (zido ((r (plataunta 42 (movo n 1)))) (celi r n))";
    assert_eq!(eval_vm(source), "43");
}

#[test]
fn unwind_protect_runs_cleanup_on_error() {
    let source = "(movo n 0) \
                  (platasi (muhe (e) n) (plataunta (upano 5) (movo n 7)))";
    assert_eq!(eval_vm(source), "7");
}

#[test]
fn unwind_protect_ignores_cleanup_value() {
    assert_eq!(eval_vm("(plataunta 42 99)"), "42");
}

#[test]
fn cleanup_error_overrides_body_error() {
    assert_eq!(
        eval_vm("(platasi (muhe (e) e) (plataunta (upano 5) (upano 9)))"),
        "9"
    );
}

#[test]
fn unwind_protect_cleanup_runs_for_builtin_errors() {
    let source = "(movo n 0) \
                  (platasi (muhe (e) n) (plataunta (gusha unu 0) (movo n 3)))";
    assert_eq!(eval_vm(source), "3");
}

#[test]
fn uncaught_raise_reports_the_value() {
    let err = eval_vm_result("(upano 42)").expect_err("expected uncaught upano");
    assert_eq!(err, "42");
}

#[test]
fn cleanup_preserves_the_original_raise_value() {
    assert_eq!(
        eval_vm("(platasi (muhe (e) e) (plataunta (upano 5) 1))"),
        "5"
    );
}

#[test]
fn cli_reports_runtime_error_and_continues() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new(env!("CARGO_BIN_EXE_mita"))
        .args(["-doprompt", "0"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn mita");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"(gusha unu 0)\n(celi 1 2)\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "mita exited with {:?}", out.status);
    assert!(stderr.contains("div 0"), "stderr: {stderr}");
    assert!(!stderr.contains("Box<dyn Any>"), "stderr: {stderr}");
    assert!(!stderr.contains("thread 'main' panicked"), "stderr: {stderr}");
    assert!(stdout.contains("3"), "stdout: {stdout}");
    assert!(!stdout.contains("> "), "unexpected prompt: {stdout}");
}

#[test]
fn cli_reports_uncaught_raise_and_continues() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new(env!("CARGO_BIN_EXE_mita"))
        .args(["-doprompt", "0"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn mita");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"(upano 42)\n(celi 2 2)\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "mita exited with {:?}", out.status);
    assert!(stderr.contains("42"), "stderr: {stderr}");
    assert!(stderr.contains("stack:"), "stderr: {stderr}");
    assert!(!stderr.contains("thread 'main' panicked"), "stderr: {stderr}");
    assert!(stdout.contains("4"), "stdout: {stdout}");
    assert!(!stdout.contains("> "), "unexpected prompt: {stdout}");
}

#[test]
fn cleanup_guard_does_not_lose_the_original_raise_value() {
    assert_eq!(
        eval_vm(
            "(platasi (muhe (e) e) \
               (plataunta (upano 5) (platasi (muhe (e) 1) 2)))"
        ),
        "5"
    );
}

#[test]
fn guard_body_captures_locals() {
    assert_eq!(
        eval_vm("(zido ((n 7)) (platasi (muhe (e) 0) n))"),
        "7"
    );
}

#[test]
fn guard_works_inside_function_body() {
    let source = "(sada ((f (muhe (n) (platasi (muhe (e) 0) (upano n)))))) (f 5)";
    assert_eq!(eval_vm(source), "0");
}

#[test]
fn guard_rejects_variadic_handler() {
    let err = eval_vm_result("(platasi (muhe args args) (upano 5))")
        .expect_err("expected handler arity error");
    assert!(err.contains("exactly one argument"), "unexpected: {err}");
}

#[test]
fn cli_file_load_error_exits_cleanly() {
    use std::process::{Command, Stdio};

    let dir = std::env::temp_dir().join(format!("mita-condition-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("error.mita");
    std::fs::write(&file, "(gusha unu 0)").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_mita"))
        .arg(&file)
        .args(["-doprompt", "0"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr.contains("div 0"), "stderr: {stderr}");
    assert!(!stderr.contains("Box<dyn Any>"), "stderr: {stderr}");
    assert!(!stderr.contains("thread 'main' panicked"), "stderr: {stderr}");
}

#[test]
fn cleanup_guard_can_catch_its_own_error_without_losing_the_body_error() {
    assert_eq!(
        eval_vm(
            "(platasi (muhe (e) e) \
               (plataunta (upano 5) (platasi (muhe (e) 1) (upano 9))))"
        ),
        "5"
    );
}

#[test]
fn top_level_unwind_cleanup_can_define_a_fresh_global() {
    assert_eq!(
        eval_vm("(in (plataunta 42 (movo fresh 1)) fresh)"),
        "1"
    );
}

#[test]
fn top_level_guard_body_can_define_a_fresh_global() {
    assert_eq!(
        eval_vm("(in (platasi (muhe (e) e) (movo guarded 1)) guarded)"),
        "1"
    );
}

#[test]
fn function_level_guard_thunk_still_cannot_create_a_global() {
    let source = "(sada ((f (muhe () (platasi (muhe (e) 1) (movo not_global 1)))))) \
                  (f) not_global";
    let err = eval_vm_result(source).expect_err("expected undefined variable");
    assert!(err.contains("undefined variable"), "unexpected: {err}");
}

#[test]
fn error_accessors_inspect_structured_errors() {
    assert_eq!(
        eval_vm("(platasi (muhe (e) (error? e)) (gusha 1 0))"),
        "da"
    );
    assert_eq!(
        eval_vm("(platasi (muhe (e) (error-kind e)) (gusha 1 0))"),
        "division-by-zero"
    );
    assert_eq!(
        eval_vm("(platasi (muhe (e) (error-message e)) (gusha 1 0))"),
        "\"div 0\""
    );
    assert_eq!(eval_vm("(error? 1)"), "nye");
}

#[test]
fn platamuhe_macro_wraps_platasi() {
    let source = format!(
        "{}\n(platamuhe (gusha 1 0) e (error-message e))",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "\"div 0\"");
}

#[test]
fn guard_catches_legacy_syscall_and_ffi_errors() {
    assert_eq!(
        eval_vm("(platasi (muhe (e) (lawa (kucha e))) (sys_accept 999))"),
        "io"
    );
    assert_eq!(
        eval_vm("(platasi (muhe (e) (lawa (kucha e))) (mite \"/definitely/missing.so\" \"f\"))"),
        "ffi"
    );
}

#[test]
fn guard_catches_builtin_error_and_vm_continues() {
    assert_eq!(
        eval_vm("(in (platasi (muhe (e) 1) (gusha unu 0)) (celi 1 2))"),
        "3"
    );
}

#[test]
fn cleanup_builtin_error_overrides_successful_body() {
    assert_eq!(
        eval_vm("(platasi (muhe (e) e) (plataunta 42 (gusha unu 0)))"),
        "(error division-by-zero \"div 0\")"
    );
}

#[test]
fn cli_globals_survive_error_reset() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new(env!("CARGO_BIN_EXE_mita"))
        .args(["-doprompt", "0"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn mita");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"(movo n 7)\n(gusha unu 0)\nn\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "mita exited with {:?}", out.status);
    assert!(stderr.contains("div 0"), "stderr: {stderr}");
    assert!(stdout.contains('7'), "stdout: {stdout}");
    assert!(!stdout.contains("> "), "unexpected prompt: {stdout}");
}

#[test]
fn cli_invalid_utf8_is_not_silent() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new(env!("CARGO_BIN_EXE_mita"))
        .args(["-doprompt", "0"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn mita");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(&[0xff, b'\n'])
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(101));
    assert!(!stderr.is_empty(), "stderr was empty");
    assert!(stderr.contains("internal panic"), "stderr: {stderr}");
}

#[test]
fn cleanup_raise_overrides_successful_body() {
    assert_eq!(
        eval_vm("(platasi (muhe (e) e) (plataunta 42 (upano 9)))"),
        "9"
    );
}

#[test]
fn guard_receives_a_structured_runtime_error() {
    assert_eq!(
        eval_vm("(platasi (muhe (e) (lawa e)) (gusha unu 0))"),
        "error"
    );
    assert_eq!(
        eval_vm("(platasi (muhe (e) (lawa (kucha e))) (gusha unu 0))"),
        "division-by-zero"
    );
    assert_eq!(
        eval_vm("(platasi (muhe (e) (lawa (kucha (kucha e)))) (gusha unu 0))"),
        "\"div 0\""
    );
}

#[test]
fn guard_does_not_swallow_internal_rust_panics() {
    // `celi` now has an identity value, so use a builtin that still has no
    // zero-argument path to provoke a genuine Rust panic.
    let err = eval_vm_result("(platasi (muhe (e) 99) (lawa))").expect_err("expected internal panic");
    assert!(err.contains("index out of bounds"), "unexpected: {err}");
}

#[test]
fn restart_case_returns_body_value_without_raising() {
    let source = format!(
        "{}\n(untamovodala 42 (use-value (v) v))",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "42");
}

#[test]
fn restart_case_invokes_named_restart_with_arguments() {
    let source = format!(
        "{}\n(untamovodala (untamovo 'use-value 7) \
          (use-value (v) (celi v 1)))",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "8");
}

#[test]
fn restart_case_uses_else_for_unknown_names() {
    let source = format!(
        "{}\n(untamovodala (untamovo 'missing 7) \
          (use-value (v) v) (else 'fallback))",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "fallback");
}

#[test]
fn nested_restart_cases_rethrow_unknown_names() {
    let source = format!(
        "{}\n(untamovodala \
          (untamovodala (untamovo 'outer 5) (inner (v) v)) \
          (outer (v) (celi v 1)))",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "6");
}

#[test]
fn restart_can_escape_a_platasi_handler() {
    let source = format!(
        "{}\n(untamovodala \
          (platasi (muhe (e) (untamovo 'use-value 7)) (gusha 1 0)) \
          (use-value (v) (celi v 1)))",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "8");
}

#[test]
fn restart_clause_supports_empty_args_and_multiple_forms() {
    let source = format!(
        "{}\n(untamovodala (untamovo 'done) \
          (done () (celi 1 1) 42))",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "42");
}

#[test]
fn untazido_returns_from_a_named_block() {
    let source = format!(
        "{}\n(untazido done (untamovo 'done 42))",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "42");
}

#[test]
fn untazido_supports_multiple_body_forms() {
    let source = format!(
        "{}\n(untazido done (celi 1 1) (untamovo 'done 7))",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "7");
}

#[test]
fn untazido_nested_blocks_choose_the_nearest_name() {
    let source = format!(
        "{}\n(untazido outer (untazido inner (untamovo 'outer 9)))",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "9");
}
