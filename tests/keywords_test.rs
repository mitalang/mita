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

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_file(name: &str, content: &str) -> String {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "mita-keywords-{}-{}-{}",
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
fn hilichurlian_letrec_while_and_case() {
    let source = "(zidokuzi ((fact (muhe (n)
        (ka (shato n 0) 1 (kuzi n (fact (lata n 1)))))))
      (fact 5))";
     assert_eq!(eval_vm(source), "120");

    let source = "(movo i 0)
      (movo acc 0)
      (domusi (aba i 5) (in (movo acc (celi acc i)) (movo i (celi i 1))))
      acc";
     assert_eq!(eval_vm(source), "10");

     assert_eq!(
        eval_vm("(dalasi 2 ((1) 'one) ((2 3) 'two-or-three) (else 'other))"),
        "two-or-three"
    );
}

#[test]
fn hilichurlian_guard_raise_and_unwind_protect() {
     assert_eq!(
        eval_vm("(platasi (muhe (e) e) (upano 7))"),
        "7"
    );

    let source = "(movo done 0)
      (platasi (muhe (e) (celi e done))
               (plataunta (upano 5) (movo done 1)))";
     assert_eq!(eval_vm(source), "6");
}

#[test]
fn hilichurlian_module_and_export() {
    let source = "(tigasada m
        (sada ((f (muhe (x) (celi x 1)))))
        (valomovo f))
      (m/f 4)";
     assert_eq!(eval_vm(source), "5");
}

#[test]
fn hilichurlian_import() {
    let path = temp_file(
        "helper.mita",
        "(tigasada helper (sada ((value (muhe () 7)))))",
    );
    let source = format!("(movoin \"{}\")\n(helper/value)", path);
     assert_eq!(eval_vm(&source), "7");
}

#[test]
fn hilichurlian_macro_keywords() {
    let source = "(samasada twice (x) `(celi ,x ,x))
      (sada ((f (muhe (n) (twice n)))))
      (f 5)";
     assert_eq!(eval_vm(source), "10");

    let source = "(samasada inc (x) (platashato (celi (nyeplata x) 1)))
      (inc 4)";
     assert_eq!(eval_vm(source), "5");
}

#[test]
fn legacy_english_aliases_still_work() {
    let source = "(letrec ((f (muhe (n)
          (ka (shato n 0) 1 (kuzi n (f (lata n 1)))))))
        (f 5))";
     assert_eq!(eval_vm(source), "120");
     assert_eq!(
        eval_vm("(while nye 1)"),
        "nil"
    );
     assert_eq!(
        eval_vm("(case 1 ((1) 'one) (else 'other))"),
        "one"
    );
     assert_eq!(
        eval_vm("(guard (muhe (e) e) (raise 3))"),
        "3"
    );
    assert_eq!(
        eval_vm("(module m (sada ((f (muhe () 1))))) (m/f)"),
        "1"
    );
}

#[test]
fn canonical_keywords_are_reserved() {
    for name in [
        "platashato",
        "nyeplata",
        "nyeplatatomo",
        "zidokuzi",
        "domusi",
        "dalasi",
        "platasi",
        "plataunta",
        "upano",
        "tigasada",
        "movoin",
        "valomovo",
        "samasada",
        "muhemovo",
    ] {
        let source = format!("(samasada {} (x) x)", name);
        let err = eval_vm_result(&source).expect_err("expected reserved error");
        assert!(err.contains("special form"), "name {}: unexpected: {err}", name);
    }
}
