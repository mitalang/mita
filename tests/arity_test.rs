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
fn fixed_params_plus_rest() {
    assert_eq!(eval_vm("((muhe (a . rest) rest) 1 2 3)"), "(2 3)");
    assert_eq!(eval_vm("((muhe (a b . rest) rest) 1 2)"), "nil");
    assert_eq!(
        eval_vm("((muhe (a b . rest) (celi a (lawa rest))) 1 2 3)"),
        "4"
    );
}

#[test]
fn pure_rest_parameters_still_work() {
    assert_eq!(eval_vm("((muhe args args) 1 2)"), "(1 2)");
    assert_eq!(eval_vm("((muhe args args))"), "nil");
    assert_eq!(eval_vm("((muhe args (lawa args)) 1 2 3)"), "1");
}

#[test]
fn too_few_fixed_args_is_a_clean_arity_error() {
    let err = eval_vm_result("((muhe (a b . rest) rest) 1)").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
    assert!(err.contains("at least 2"), "unexpected: {err}");
}

#[test]
fn tail_calls_pack_rest_correctly() {
    let source = "(sada ((f (muhe (n . rest)
        (ka (shato n 0) rest (f (lata n 1) n))))))
      (f 3)";
    assert_eq!(eval_vm(source), "(1)");
}

#[test]
fn rest_is_captured_by_nested_closures() {
    let source = "(zido ((f (muhe (a . rest) (muhe () rest))))
      ((f 1 2 3)))";
    assert_eq!(eval_vm(source), "(2 3)");
}

#[test]
fn optional_parameters_default_to_nil() {
    assert_eq!(
        eval_vm("((muhe (a &kucha b c) (vector a b c)) 1)"),
        "#(1 nil nil)"
    );
    assert_eq!(
        eval_vm("((muhe (a &kucha b c) (vector a b c)) 1 2)"),
        "#(1 2 nil)"
    );
    assert_eq!(
        eval_vm("((muhe (a &kucha b c) (vector a b c)) 1 2 3)"),
        "#(1 2 3)"
    );
}

#[test]
fn optional_parameters_combine_with_tiga_rest() {
    assert_eq!(
        eval_vm("((muhe (a &kucha b . rest) (vector a b rest)) 1)"),
        "#(1 nil nil)"
    );
    assert_eq!(
        eval_vm("((muhe (a &kucha b . rest) (vector a b rest)) 1 2 3 4)"),
        "#(1 2 (3 4))"
    );
    assert_eq!(
        eval_vm("((muhe (a &tiga rest) (vector a rest)) 1 2 3)"),
        "#(1 (2 3))"
    );
}

#[test]
fn optional_parameters_enforce_the_upper_bound() {
    let err = eval_vm_result("((muhe (a &kucha b) a) 1 2 3)").expect_err("expected arity error");
    assert!(err.contains("1 to 2"), "unexpected: {err}");
}

#[test]
fn sama_keyword_parameters_bind_by_name() {
    assert_eq!(
        eval_vm("((muhe (a &sama b c) (vector a b c)) 1 &b 2 &c 3)"),
        "#(1 2 3)"
    );
    assert_eq!(
        eval_vm("((muhe (a &sama b c) (vector a b c)) 1 &c 3 &b 2)"),
        "#(1 2 3)"
    );
    assert_eq!(
        eval_vm("((muhe (a &sama b c) (vector a b c)) 1 &b 2)"),
        "#(1 2 nil)"
    );
}

#[test]
fn sama_combines_with_optional_parameters_and_movo() {
    assert_eq!(
        eval_vm("((muhe (a &kucha x &sama b) (vector a x b)) 1 9 &b 7)"),
        "#(1 9 7)"
    );
    assert_eq!(
        eval_vm("((muhe (&sama b) (in (movo b 2) b)) &b 1)"),
        "2"
    );
}

#[test]
fn sama_keyword_errors_are_clean() {
    let err = eval_vm_result("((muhe (a &sama b) a) 1 2)")
        .expect_err("expected keyword list error");
    assert!(err.contains("keyword"), "unexpected: {err}");
    let err = eval_vm_result("(muhe (a &sama b &tiga rest) a)")
        .expect_err("expected marker conflict");
    assert!(err.contains("&sama"), "unexpected: {err}");
}

#[test]
fn muhedala_dispatches_by_arity() {
    let source = format!(
        "{}\n(movo f (muhedala (() 0) ((a) (celi a 1)) ((a b) (celi a b))))\n(tiga (f) (f 10) (f 10 20))",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "(0 11 30)");
}

#[test]
fn muhedala_supports_rest_and_dotted_clauses() {
    let source = format!(
        "{}\n(movo f (muhedala ((a) 'one) (args (tigamani args))))\n(movo g (muhedala ((a . rest) (tiga a rest))))\n(tiga (f 1) (f 1 2) (g 1 2 3))",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "(one 2 (1 (2 3)))");
}

#[test]
fn muhedala_no_matching_arity_raises_arity_error() {
    let source = format!(
        "{}\n(platasi (muhe (e) (lawa (kucha e))) ((muhedala ((a) a))))",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "arity");
}

#[test]
fn muhedala_clause_runs_multiple_body_forms() {
    let source = format!(
        "{}\n((muhedala ((a) (celi a 1) (celi a 2))) 10)",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "12");
}
