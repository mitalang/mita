use std::panic::{catch_unwind, AssertUnwindSafe};
use std::process::Command;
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

#[test]
fn basic_char_literals_round_trip() {
    assert_eq!(eval_vm("#\\a"), "#\\a");
    assert_eq!(eval_vm("#\\Z"), "#\\Z");
    assert_eq!(eval_vm("#\\#"), "#\\#");
    assert_eq!(eval_vm("#\\("), "#\\(");
}

#[test]
fn named_char_literals() {
    assert_eq!(eval_vm("#\\space"), "#\\space");
    assert_eq!(eval_vm("#\\newline"), "#\\newline");
    assert_eq!(eval_vm("#\\tab"), "#\\tab");
    assert_eq!(eval_vm("#\\return"), "#\\return");
    assert_eq!(eval_vm("#\\nul"), "#\\nul");
    assert_eq!(eval_vm("#\\backslash"), "#\\\\");
}

#[test]
fn hex_char_literals() {
    assert_eq!(eval_vm("#\\x41"), "#\\A");
    assert_eq!(eval_vm("#\\x30"), "#\\0");
    assert_eq!(eval_vm("#\\x0"), "#\\nul");
}

#[test]
fn unknown_char_names_are_clean_errors() {
    let err = eval_vm_result("#\\foo").expect_err("expected unknown char error");
    assert!(err.contains("character name"), "unexpected: {err}");
    let err = eval_vm_result("#\\").expect_err("expected unterminated char error");
    assert!(err.contains("character literal"), "unexpected: {err}");
}

#[test]
fn chars_compare_only_with_chars() {
    assert_eq!(eval_vm("(shato #\\a #\\a)"), "da");
    assert_eq!(eval_vm("(shato #\\a #\\b)"), "nye");
    assert_eq!(eval_vm("(nyeshato #\\a #\\b)"), "da");
    assert_eq!(eval_vm("(shato #\\a \"a\")"), "nye");
    assert_eq!(eval_vm("(shato 97 #\\a)"), "nye");
}

#[test]
fn chars_are_not_numbers() {
    assert_eq!(eval_vm("(numberp #\\a)"), "nye");
    let err = eval_vm_result("(celi #\\a 1)").expect_err("expected type error");
    assert!(err.contains("number"), "unexpected: {err}");
}

#[test]
fn chars_work_in_quotes_and_lists() {
    assert_eq!(eval_vm("'#\\a"), "#\\a");
    assert_eq!(eval_vm("(lawa (upa #\\a '()))"), "#\\a");
    assert_eq!(eval_vm("(upa #\\a #\\b)"), "(#\\a . #\\b)");
}

#[test]
fn chars_follow_the_only_da_is_true_rule() {
    assert_eq!(eval_vm("(ka #\\a 1 2)"), "2");
    assert_eq!(eval_vm("(ka da 1 2)"), "1");
}

#[test]
fn string_length_counts_chars_not_bytes() {
    assert_eq!(eval_vm("(string_length \"hello\")"), "5");
    assert_eq!(eval_vm("(string_length \"héllo\")"), "5");
    assert_eq!(eval_vm("(string_length \"\")"), "0");
    assert_eq!(eval_vm("(string_length \"日本語\")"), "3");
}

#[test]
fn string_ref_returns_chars_by_char_index() {
    assert_eq!(eval_vm("(string_ref \"hello\" 0)"), "#\\h");
    assert_eq!(eval_vm("(string_ref \"héllo\" 1)"), "#\\é");
    assert_eq!(eval_vm("(string_ref \"日本語\" 2)"), "#\\語");
}

#[test]
fn substring_uses_char_indices() {
    assert_eq!(eval_vm("(substring \"héllo\" 1 3)"), "\"él\"");
    assert_eq!(eval_vm("(substring \"héllo\" 2)"), "\"llo\"");
    assert_eq!(eval_vm("(substring \"hello\" 0 0)"), "\"\"");
    assert_eq!(eval_vm("(substring \"hello\" 5)"), "\"\"");
    assert_eq!(eval_vm("(substring \"日本語\" 1 2)"), "\"本\"");
}

#[test]
fn string_index_errors_are_clean() {
    for source in [
        "(string_ref \"abc\" 3)",
        "(string_ref \"abc\" (lata 1))",
        "(substring \"abc\" 2 1)",
        "(substring \"abc\" 0 4)",
        "(substring \"abc\" (lata 1))",
    ] {
        let err = eval_vm_result(source).expect_err("expected index error");
        assert!(err.contains("index"), "source: {source}, unexpected: {err}");
    }
}

#[test]
fn string_builtin_type_and_arity_errors_are_clean() {
    let err = eval_vm_result("(string_length 1)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(substring 'foo 0 1)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(string_ref \"abc\" 1.5)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(string_ref \"abc\")").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}

#[test]
fn string_equality_is_variadic() {
    assert_eq!(eval_vm("(string=? \"a\" \"a\")"), "da");
    assert_eq!(eval_vm("(string=? \"a\" \"b\")"), "nye");
    assert_eq!(eval_vm("(string=? \"a\" \"a\" \"a\")"), "da");
    assert_eq!(eval_vm("(string=? \"a\" \"a\" \"b\")"), "nye");
    let err = eval_vm_result("(string=? \"a\")").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
    let err = eval_vm_result("(string=? \"a\" 1)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
}

#[test]
fn symbol_and_string_conversions_round_trip() {
    assert_eq!(eval_vm("(symbol->string (string->symbol \"foo\"))"), "\"foo\"");
    assert_eq!(eval_vm("(symbol->string 'foo)"), "\"foo\"");
    assert_eq!(eval_vm("(string->symbol \"foo\")"), "foo");
    let err = eval_vm_result("(string->symbol 1)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(symbol->string \"foo\")").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
}

#[test]
fn number_to_string_uses_stable_formatting() {
    assert_eq!(eval_vm("(number->string 42)"), "\"42\"");
    assert_eq!(eval_vm("(number->string (lata 5))"), "\"-5\"");
    assert_eq!(eval_vm("(number->string 1.5)"), "\"1.5\"");
    assert_eq!(eval_vm("(number->string 3.0)"), "\"3.0\"");
    let err = eval_vm_result("(number->string \"x\")").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn run_cli_file(source: &str) -> String {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "mita-char-cli-{}-{}-{}",
        std::process::id(),
        n,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("prog.mita");
    std::fs::write(&path, source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_mita"))
        .arg(&path)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "mita failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn display_is_human_readable() {
    assert_eq!(run_cli_file("(display \"hi\")"), "hinil\n");
    assert_eq!(run_cli_file("(display \"a\" \"b\")"), "a bnil\n");
    assert_eq!(run_cli_file("(display #\\a)"), "anil\n");
}

#[test]
fn write_is_machine_readable() {
    assert_eq!(run_cli_file("(write \"hi\")"), "\"hi\"nil\n");
    assert_eq!(run_cli_file("(write #\\a)"), "#\\anil\n");
}

#[test]
fn format_supports_display_write_escape_and_newline() {
    assert_eq!(
        eval_vm("(format \"~a/~s\" \"x\" \"x\")"),
        "\"x/\\\"x\\\"\""
    );
    assert_eq!(eval_vm("(format \"~~\")"), "\"~\"");
    assert_eq!(eval_vm("(format \"~a\")"), "\"nil\"");
    assert_eq!(eval_vm("(format \"~a~%b\" 1)"), "\"1\\nb\"");
}

#[test]
fn format_errors_are_clean() {
    let err = eval_vm_result("(format 1)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(format \"~q\")").expect_err("expected directive error");
    assert!(err.contains("directive"), "unexpected: {err}");
    let err = eval_vm_result("(format \"~\")").expect_err("expected trailing error");
    assert!(err.contains("trailing"), "unexpected: {err}");
}
