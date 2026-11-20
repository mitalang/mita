use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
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
        "mita-file-{}-{}-{}",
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

fn quote(value: &str) -> String {
    format!(
        "\"{}\"",
        value.replace('\\', "\\\\").replace('"', "\\\"")
    )
}

fn path_string(path: &PathBuf) -> String {
    quote(&path.display().to_string())
}

#[test]
fn write_append_size_and_read() {
    let dir = tempdir();
    let path = dir.join("data.txt");
    let p = path_string(&path);
    assert_eq!(
        eval_vm(&format!("(sys_write_file {} \"hello\")", p)),
        "5"
    );
    assert_eq!(eval_vm(&format!("(sys_read_file {})", p)), "\"hello\"");
    assert_eq!(
        eval_vm(&format!("(sys_append_file {} \" world\")", p)),
        "6"
    );
    assert_eq!(
        eval_vm(&format!("(sys_read_file {})", p)),
        "\"hello world\""
    );
    assert_eq!(eval_vm(&format!("(sys_file_size {})", p)), "11");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mkdir_is_dir_and_list_dir() {
    let dir = tempdir();
    let sub = dir.join("sub");
    let p = path_string(&sub);
    assert_eq!(eval_vm(&format!("(sys_mkdir {})", p)), "da");
    assert_eq!(eval_vm(&format!("(sys_is_dir {})", p)), "da");
    std::fs::write(sub.join("b.txt"), "b").unwrap();
    std::fs::write(sub.join("a.txt"), "a").unwrap();
    assert_eq!(
        eval_vm(&format!("(sys_list_dir {})", p)),
        "(\"a.txt\" \"b.txt\")"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn delete_and_rename() {
    let dir = tempdir();
    let original = dir.join("old.txt");
    let renamed = dir.join("new.txt");
    let original_p = path_string(&original);
    let renamed_p = path_string(&renamed);
    std::fs::write(&original, "x").unwrap();
    assert_eq!(
        eval_vm(&format!(
            "(sys_rename_file {} {})",
            original_p, renamed_p
        )),
        "da"
    );
    assert_eq!(
        eval_vm(&format!("(sys_read_file {})", renamed_p)),
        "\"x\""
    );
    assert_eq!(
        eval_vm(&format!("(sys_delete_file {})", renamed_p)),
        "da"
    );
    assert_eq!(
        eval_vm(&format!("(sys_delete_file {})", renamed_p)),
        "nye"
    );
    assert_eq!(
        eval_vm(&format!("(sys_rename_file {} {})", original_p, renamed_p)),
        "nye"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn file_errors_are_clean() {
    let dir = tempdir();
    let missing = path_string(&dir.join("missing"));
    for source in [
        format!("(sys_file_size {})", missing),
        format!("(sys_list_dir {})", missing),
    ] {
        let err = eval_vm_result(&source).expect_err("expected io error");
        assert!(err.contains("io"), "source: {source}, unexpected: {err}");
    }
    for source in [
        "(sys_write_file 1 \"x\")".to_string(),
        "(sys_file_size 1)".to_string(),
        "(sys_delete_file 1)".to_string(),
    ] {
        let err = eval_vm_result(&source).expect_err("expected type error");
        assert!(err.contains("type"), "source: {source}, unexpected: {err}");
    }
    let err = eval_vm_result("(sys_write_file \"x\")").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
    let _ = std::fs::remove_dir_all(&dir);
}
