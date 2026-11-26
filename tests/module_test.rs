use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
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

const MATH: &str = "(tigasada math
  (sada ((add (muhe (a b) (celi a b)))))
  (movo pi 3))";

#[test]
fn module_defines_qualified_functions_and_values() {
    assert_eq!(eval_vm(&format!("{}\n(math/add 2 3)", MATH)), "5");
    assert_eq!(eval_vm(&format!("{}\nmath/pi", MATH)), "3");
}

#[test]
fn module_internal_calls_resolve_to_the_module() {
    let source = "(tigasada m
      (sada ((double (muhe (x) (celi x x)))
             (quad (muhe (x) (double (double x)))))))
      (m/quad 2)";
    assert_eq!(eval_vm(source), "8");
}

#[test]
fn module_mutual_recursion_works() {
    let source = "(tigasada m
      (sada ((myeven (muhe (n) (ka (shato n 0) da (myodd (lata n 1)))))
             (myodd (muhe (n) (ka (shato n 0) nye (myeven (lata n 1))))))))
      (m/myeven 10)";
    assert_eq!(eval_vm(source), "da");
}

#[test]
fn modules_do_not_collide_on_same_names() {
    let source = "(tigasada a (sada ((f (muhe () 1)))))
                  (tigasada b (sada ((f (muhe () 2)))))
                  (celi (a/f) (b/f))";
    assert_eq!(eval_vm(source), "3");
}

#[test]
fn module_globals_can_be_mutated_from_module_functions() {
    let source = "(tigasada m
      (movo n 0)
      (sada ((inc (muhe () (movo n (celi n unu)))))))
      (m/inc) (m/inc) m/n";
    assert_eq!(eval_vm(source), "2");
}

#[test]
fn modules_can_call_other_modules_by_qualified_name() {
    let source = "(tigasada a (sada ((f (muhe (x) (celi x 1))))))
                  (tigasada b (sada ((g (muhe (x) (a/f x))))))
                  (b/g 4)";
    assert_eq!(eval_vm(source), "5");
}

#[test]
fn unqualified_module_names_are_not_globally_visible() {
    let err = eval_vm_result("(tigasada m (sada ((f (muhe () 1))))) (f)")
        .expect_err("expected undefined function");
    assert!(err.contains("undefined function"), "unexpected: {err}");
}

#[test]
fn nested_modules_are_rejected() {
    let err = eval_vm_result("(tigasada outer (tigasada inner (sada ((f (muhe () 1))))))")
        .expect_err("expected nested tigasada error");
    assert!(err.contains("nested modules"), "unexpected: {err}");
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_file(name: &str, content: &str) -> String {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "mita-tigasada-{}-{}-{}",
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
fn import_loads_a_module_file() {
    let path = temp_file(
        "helper.mita",
        "(tigasada helper (valomovo double) (sada ((double (muhe (x) (celi x x))))))",
    );
    let source = format!("(movoin \"{}\")\n(helper/double 4)", path);
    assert_eq!(eval_vm(&source), "8");
}

#[test]
fn import_is_cached() {
    let path = temp_file("count.mita", "(movo count (celi count 1))");
    let source = format!(
        "(movo count 0)\n(movoin \"{}\")\n(movoin \"{}\")\ncount",
        path, path
    );
    assert_eq!(eval_vm(&source), "1");
}

#[test]
fn import_inside_a_module_uses_the_module_context() {
    let path = temp_file("lib.mita", "(sada ((f (muhe () 42))))");
    let source = format!("(tigasada m (movoin \"{}\"))\n(m/f)", path);
    assert_eq!(eval_vm(&source), "42");
}

#[test]
fn import_resolves_relative_to_the_importer() {
    let helper = PathBuf::from(temp_file("helper.mita", "(sada ((value (muhe () 7))))"));
    let dir = helper.parent().unwrap().to_path_buf();
    let lib = dir.join("lib.mita");
    std::fs::write(
        &lib,
        "(movoin \"helper.mita\")\n(sada ((from-lib (muhe () (value)))))\n",
    )
    .unwrap();
    let source = format!("(movoin \"{}\")\n(from-lib)", lib.display());
    assert_eq!(eval_vm(&source), "7");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn circular_imports_are_rejected() {
    let a = PathBuf::from(temp_file("a.mita", ""));
    let b = a.parent().unwrap().join("b.mita");
    std::fs::write(&a, format!("(movoin \"{}\")\n", b.display())).unwrap();
    std::fs::write(&b, format!("(movoin \"{}\")\n", a.display())).unwrap();

    let source = format!("(movoin \"{}\")", a.display());
    let err = eval_vm_result(&source).expect_err("expected circular import error");
    assert!(err.contains("circular import"), "unexpected: {err}");
    let _ = std::fs::remove_dir_all(a.parent().unwrap());
}

#[test]
fn missing_import_is_a_clean_error() {
    let err = eval_vm_result("(movoin \"/definitely/missing/mita-file.mita\")")
        .expect_err("expected movoin error");
    assert!(err.contains("movoin"), "unexpected: {err}");
    assert!(err.contains("searched"), "unexpected: {err}");
}

fn temp_dir_with(name: &str, content: &str) -> (PathBuf, PathBuf) {
    let path = PathBuf::from(temp_file(name, content));
    let dir = path.parent().unwrap().to_path_buf();
    (dir, path)
}

fn run_cli(cwd: &Path, search: Option<&Path>, script: &str) -> String {
    let dir = PathBuf::from(temp_file("main.mita", script))
        .parent()
        .unwrap()
        .to_path_buf();
    let script_path = dir.join("main.mita");
    let mut command = Command::new(env!("CARGO_BIN_EXE_mita"));
    command.current_dir(cwd).arg(&script_path);
    match search {
        Some(path) => {
            command.env("MITA_PATH", path);
        }
        None => {
            command.env_remove("MITA_PATH");
        }
    }
    let out = command.output().unwrap();
    assert!(
        out.status.success(),
        "mita failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn import_searches_mita_path() {
    let (lib_dir, _) = temp_dir_with(
        "lib.mita",
        "(tigasada lib (sada ((f (muhe () 9)))))",
    );
    let cwd = std::env::temp_dir();
    let out = run_cli(
        &cwd,
        Some(&lib_dir),
        "(movoin \"lib.mita\")
(lib/f)",
    );
    assert_eq!(out.trim(), "9");
    let _ = std::fs::remove_dir_all(&lib_dir);
}

#[test]
fn cwd_import_wins_over_mita_path() {
    let (cwd_dir, _) = temp_dir_with(
        "local.mita",
        "(tigasada local (sada ((value (muhe () 1)))))",
    );
    let (search_dir, _) = temp_dir_with(
        "local.mita",
        "(tigasada local (sada ((value (muhe () 2)))))",
    );
    let out = run_cli(
        &cwd_dir,
        Some(&search_dir),
        "(movoin \"local.mita\")
(local/value)",
    );
    assert_eq!(out.trim(), "1");
    let _ = std::fs::remove_dir_all(&cwd_dir);
    let _ = std::fs::remove_dir_all(&search_dir);
}

#[test]
fn import_cache_uses_the_canonical_path() {
    let (cwd_dir, path) = temp_dir_with("count.mita", "(movo count (celi count 1))");
    let script = format!(
        "(movo count 0)
(movoin \"count.mita\")
(movoin \"{}\")
count",
        path.display()
    );
    let out = run_cli(&cwd_dir, None, &script);
    assert_eq!(out.trim(), "1");
    let _ = std::fs::remove_dir_all(&cwd_dir);
}
