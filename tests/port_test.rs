use std::panic::{catch_unwind, AssertUnwindSafe};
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
fn fresh_port_is_empty_and_prints_as_a_port() {
    assert_eq!(eval_vm("(get-output-string (open-output-string))"), "\"\"");
    assert_eq!(eval_vm("(open-output-string)"), "#<output-string>");
    assert_eq!(eval_vm("(port? (open-output-string))"), "da");
    assert_eq!(eval_vm("(port? '())"), "nye");
}

#[test]
fn write_to_uses_machine_readable_output() {
    assert_eq!(
        eval_vm("(movo p (open-output-string)) (write-to p 1 2) (get-output-string p)"),
        "\"1 2\""
    );
    assert_eq!(
        eval_vm("(movo p (open-output-string)) (write-to p \"x\") (get-output-string p)"),
        "\"\\\"x\\\"\""
    );
    assert_eq!(
        eval_vm("(movo p (open-output-string)) (write-to p #\\a) (get-output-string p)"),
        "\"#\\\\a\""
    );
}

#[test]
fn display_to_uses_human_readable_output() {
    assert_eq!(
        eval_vm(
            "(movo p (open-output-string)) (display-to p \"x\" #\\a 1) (get-output-string p)"
        ),
        "\"x a 1\""
    );
}

#[test]
fn write_string_appends_raw_text() {
    assert_eq!(
        eval_vm(
            "(movo p (open-output-string)) (write-string p \"raw\") (write-string p \"!\") (get-output-string p)"
        ),
        "\"raw!\""
    );
}

#[test]
fn ports_are_independent_and_identity_compared() {
    let source = "(movo a (open-output-string))
      (movo b (open-output-string))
      (write-string a \"a\")
      (write-string b \"b\")
      (celi (string_length (get-output-string a))
            (string_length (get-output-string b)))";
    assert_eq!(eval_vm(source), "2");
    assert_eq!(
        eval_vm("(movo p (open-output-string)) (shato p p)"),
        "da"
    );
    assert_eq!(
        eval_vm("(shato (open-output-string) (open-output-string))"),
        "nye"
    );
}

#[test]
fn closed_ports_reject_writes_but_keep_their_text() {
    let err = eval_vm_result(
        "(movo p (open-output-string)) (write-string p \"x\") (close-port p) (write-to p 1)",
    )
    .expect_err("expected closed port error");
    assert!(err.contains("port"), "unexpected: {err}");

    let source = "(movo p (open-output-string))
      (write-string p \"x\")
      (close-port p)
      (get-output-string p)";
    assert_eq!(eval_vm(source), "\"x\"");
    assert_eq!(
        eval_vm("(movo p (open-output-string)) (close-port p) p"),
        "#<output-string closed>"
    );
}

#[test]
fn port_errors_are_clean() {
    let err = eval_vm_result("(write-to 1 2)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(write-string (open-output-string) 1)")
        .expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(get-output-string 1)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(write-string (open-output-string))")
        .expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_file(name: &str, content: &str) -> String {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "mita-port-{}-{}-{}",
        std::process::id(),
        n,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, content).unwrap();
    path.display().to_string()
}

#[test]
fn input_string_ports_read_lines_and_chars() {
    let source = "(movo p (open-input-string \"a\\nbé\\n\"))
      (vector (read-line p) (read-line p) (read-line p))";
    assert_eq!(eval_vm(source), "#(\"a\" \"bé\" nil)");

    let source = "(movo p (open-input-string \"aé\"))
      (vector (read-char p) (read-char p) (read-char p))";
    assert_eq!(eval_vm(source), "#(#\\a #\\é nil)");
}

#[test]
fn input_file_ports_read_content() {
    let path = temp_file("input.txt", "one\ntwé\n");
    let source = format!(
        "(movo p (open-input-file \"{}\"))
         (vector (read-line p) (read-line p) (read-char p))",
        path
    );
    assert_eq!(eval_vm(&source), "#(\"one\" \"twé\" nil)");
    let _ = std::fs::remove_dir_all(std::path::Path::new(&path).parent().unwrap());
}

#[test]
fn output_file_ports_write_content() {
    let path = temp_file("output.txt", "");
    let source = format!(
        "(movo p (open-output-file \"{}\"))
         (write-to p 1 \"x\")
         (display-to p \"y\")
         (write-string p \"!\")
         (close-port p)
         (sys_read_file \"{}\")",
        path, path
    );
    assert_eq!(eval_vm(&source), "\"1 \\\"x\\\"y!\"");
    let _ = std::fs::remove_dir_all(std::path::Path::new(&path).parent().unwrap());
}

#[test]
fn all_port_kinds_are_ports_and_compare_by_identity() {
    let path = temp_file("p.txt", "x");
    let source = format!(
        "(vector (port? (open-output-string))
               (port? (open-input-string \"\"))
               (port? (open-input-file \"{}\"))
               (port? (open-output-file \"{}\"))
               (port? 1))",
        path, path
    );
    assert_eq!(eval_vm(&source), "#(da da da da nye)");
    assert_eq!(
        eval_vm("(movo p (open-input-string \"x\")) (shato p p)"),
        "da"
    );
    let _ = std::fs::remove_dir_all(std::path::Path::new(&path).parent().unwrap());
}

#[test]
fn closed_input_and_output_ports_reject_io() {
    let source = "(movo p (open-input-string \"x\")) (close-port p) (read-line p)";
    let err = eval_vm_result(source).expect_err("expected closed port error");
    assert!(err.contains("port"), "unexpected: {err}");

    let path = temp_file("closed.txt", "");
    let source = format!(
        "(movo p (open-output-file \"{}\")) (close-port p) (write-string p \"x\")",
        path
    );
    let err = eval_vm_result(&source).expect_err("expected closed port error");
    assert!(err.contains("port"), "unexpected: {err}");
    let _ = std::fs::remove_dir_all(std::path::Path::new(&path).parent().unwrap());
}

#[test]
fn file_and_input_ports_are_not_output_strings() {
    let path = temp_file("not-string.txt", "x");
    let err = eval_vm_result(&format!(
        "(get-output-string (open-input-file \"{}\"))",
        path
    ))
    .expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let _ = std::fs::remove_dir_all(std::path::Path::new(&path).parent().unwrap());
}
