use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use mita::backend::build::{build_files, BuildOptions};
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

fn tools_available() -> bool {
    for tool in ["mlir-translate", "llc"] {
        if Command::new(tool)
            .arg("--version")
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false)
        {
            continue;
        }
        let mut found = false;
        if let Ok(entries) = std::fs::read_dir("/usr/lib") {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = path
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if name.starts_with("llvm-") && path.join("bin").join(tool).exists() {
                    found = true;
                    break;
                }
            }
        }
        if !found {
            return false;
        }
    }
    true
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn tempdir() -> PathBuf {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "mita-parity-{}-{}-{}",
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

fn eval_native(source: &str) -> String {
    let dir = tempdir();
    let src = dir.join("prog.mita");
    std::fs::write(&src, source).unwrap();
    let exe = dir.join("prog");
    build_files(
        &[src.display().to_string()],
        &BuildOptions {
            target: "x86_64-unknown-linux-gnu".into(),
            output: exe.clone(),
            emit_mlir: None,
            emit_object: false,
            keep_temps: false,
        },
    )
    .unwrap();
    let out = Command::new(&exe).output().unwrap();
    assert!(
        out.status.success(),
        "native program failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn assert_parity(source: &str) {
    let vm = match catch_unwind(AssertUnwindSafe(|| eval_vm(source))) {
        Ok(value) => value,
        Err(payload) => {
            if let Some(err) = payload.downcast_ref::<mita::Error>() {
                panic!("vm failed for {source}: {}", err.0);
            }
            if let Some(err) = payload.downcast_ref::<mita::vm::error::RuntimeError>() {
                panic!("vm failed for {source}: {}: {}", err.kind, err.message);
            }
            if let Some(err) = payload.downcast_ref::<&str>() {
                panic!("vm failed for {source}: {}", err);
            }
            if let Some(err) = payload.downcast_ref::<String>() {
                panic!("vm failed for {source}: {}", err);
            }
            panic!("vm failed for {source}");
        }
    };
    let native = eval_native(source);
    assert_eq!(vm, native, "parity mismatch for: {source}");
}

#[test]
fn vm_and_native_agree_on_the_supported_subset() {
    if !tools_available() {
        return;
    }
    for source in [
        "(celi 20 22)",
        "(lawa (upa 1 2))",
        "(sada ((fact (muhe (n)
            (ka (shato n 0) 1 (kuzi n (fact (lata n 1))))))))
         (fact 5)",
        "(sada ((f (muhe (a b . rest)
            (celi a (celi b (lawa rest)))))))
         (f 1 2 3)",
        "(sada ((f (muhe (a b . rest)
            (celi a (celi b (lawa rest)))))
                (call-it (muhe (fn) (muhemovo fn 1 2 3)))))
         (call-it f)",
        "(muhemovo (muhe (x) (celi x 1)) 2)",
        "(sada ((make (muhe (n) (muhe () n))))) ((make 7))",
        "(sada ((make (muhe (n) (muhe () (muhe () n)))))) (((make 5)))",
        "(sada ((make (muhe (n) (upa (muhe () n) (muhe (x) (movo n x)))))))
         (zido ((p (make 1))) (in ((kucha p) 9) ((lawa p))))",
        "(string_length \"héllo\")",
        "(substring \"hello\" 1 3)",
        "(substring \"hello\" 2)",
        "(string=? \"a\" \"a\" \"a\")",
        "(string=? \"a\" \"b\")",
        "(string->symbol \"foo\")",
        "(symbol->string 'foo)",
        "(number->string 42)",
        "(samasada square (x) (platashato (kuzi ,x ,x)))\n(square 5)",
        "(sys_url_decode \"a%20b+c\")",
        "(sys_string_ends_with \"hello\" \"llo\")",
        "(sys_http_body_length \"HTTP/1.1 200 OK\r\n\r\nhello\")",
        "(sys_http_parse_request \"GET /a?b=1 HTTP/1.1\r\nX: y\r\nZ: w\r\n\r\nbody\")",
        "(platasi (muhe (e) e) (upano 'boom))",
        "(zido ((n 0)) (in (platasi (muhe (e) n) (plataunta (upano 'x) (movo n 1))) n))",
    ] {
        assert_parity(source);
    }
}

#[test]
fn parity_matrix_covers_errors_and_values() {
    if !tools_available() {
        return;
    }
    assert_parity("\"hello\"");
    assert_parity("(shato (upa 1 2) (upa 1 2))");
    assert_parity("(sada ((f (muhe (x) (celi x 1))))) (muhemovo f 4)");
}
