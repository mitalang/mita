use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use mita::compiler::Compiler;
use mita::vm::builtins::register_all;
use mita::vm::value::Closure;
use mita::vm::VM;
use mita::{Context, Expr, Parser};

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

fn eval_tree(source: &str) -> String {
    let mut context = Context::new(0);
    let mut result = Rc::new(Expr::Nil);
    for expr in parse_all(source) {
        result = context.eval_toplevel(expr);
    }
    result.to_string()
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

fn eval_vm_lines(lines: &[&str]) -> Vec<String> {
    let mut vm = new_vm();
    let mut results = Vec::new();
    for line in lines {
        let exprs = parse_all(line);
        results.push(run_exprs(&mut vm, &exprs));
    }
    results
}

#[test]
fn nil_nya_and_empty_list_are_the_same_value() {
    for source in ["(shato '() nil)", "(shato '() nya)", "(shato nil nya)"] {
        assert_eq!(eval_tree(source), "da", "tree: {source}");
        assert_eq!(eval_vm(source), "da", "vm: {source}");
    }
}

#[test]
fn nye_is_not_the_empty_list() {
    for source in ["(shato nye '())", "(shato nye nil)", "(shato nye nya)"] {
        assert_eq!(eval_tree(source), "nye", "tree: {source}");
        assert_eq!(eval_vm(source), "nye", "vm: {source}");
    }
}

#[test]
fn top_level_movo_defines_a_global() {
    assert_eq!(eval_vm("(movo counter 42) counter"), "42");
    assert_eq!(eval_tree("(movo counter 42) counter"), "42");
}

#[test]
fn function_reads_a_global() {
    let source = "(movo counter 42) \
                  (sada ((get_counter (muhe () counter)))) \
                  (get_counter)";
    assert_eq!(eval_vm(source), "42");
}

#[test]
fn function_updates_an_existing_global() {
    let source = "(movo counter 1) \
                  (sada ((inc_counter (muhe () (movo counter (celi counter unu)))))) \
                  (inc_counter) \
                  (inc_counter) \
                  counter";
    assert_eq!(eval_vm(source), "3");
}

#[test]
fn globals_persist_across_repl_lines() {
    let results = eval_vm_lines(&[
        "(movo answer 41)",
        "(movo answer (celi answer unu))",
        "answer",
    ]);
    assert_eq!(
        results,
        vec!["41".to_string(), "42".to_string(), "42".to_string()]
    );
}

#[test]
fn unbound_global_read_fails_loudly() {
    let err = eval_vm_result("no_such_variable").expect_err("expected undefined-variable error");
    assert!(err.contains("undefined variable"), "unexpected error: {err}");
}

#[test]
fn function_level_movo_does_not_create_a_global() {
    let source = "(sada ((bad (muhe () (movo typo 1))))) (bad)";
    assert!(
        eval_vm_result(source).is_err(),
        "movo must not create a missing global"
    );
}

#[test]
fn fixed_arity_rejects_too_few_arguments() {
    let source = "(sada ((f (muhe (x y) (celi x y))))) (f 1)";
    let err = eval_vm_result(source).expect_err("expected arity error");
    assert!(err.contains("arity mismatch"), "unexpected error: {err}");
}

#[test]
fn fixed_arity_rejects_too_many_arguments() {
    let source = "(sada ((f (muhe (x y) (celi x y))))) (f 1 2 3)";
    let err = eval_vm_result(source).expect_err("expected arity error");
    assert!(err.contains("arity mismatch"), "unexpected error: {err}");
}

#[test]
fn variadic_lambda_still_accepts_any_count() {
    let source = "(sada ((v (muhe args args)))) (v 1 2 3)";
    assert_eq!(eval_vm(source), "(1 2 3)");
}

#[test]
fn cond_quote_clause_only_falls_back_when_last() {
    for source in ["(dala (nye 'a) 'b (da 'c))", "(dala (nye 'a) '(1 2) (da 'c))"] {
        assert_eq!(eval_tree(source), "c", "tree: {source}");
        assert_eq!(eval_vm(source), "c", "vm: {source}");
    }
    assert_eq!(eval_tree("(dala (nye 'a) 'b)"), "b");
    assert_eq!(eval_vm("(dala (nye 'a) 'b)"), "b");
}

#[test]
fn zido_shadow_restores_outer_binding() {
    let source = "(zido ((x 1)) (in (zido ((x 2)) x) x))";
    assert_eq!(eval_tree(source), "1");
    assert_eq!(eval_vm(source), "1");

    let source = "(sada ((f (muhe (x) (in (zido ((x 2)) x) x))))) (f 1)";
    assert_eq!(eval_tree(source), "1");
    assert_eq!(eval_vm(source), "1");
}

#[test]
fn tail_call_arity_is_checked() {
    let source = "(sada ((f (muhe (x y) (celi x y))) (g (muhe (x) (f x))))) (g 1)";
    let err = eval_vm_result(source).expect_err("expected tail arity error");
    assert!(err.contains("arity mismatch"), "unexpected error: {err}");
}

#[test]
fn tail_call_to_local_closure_checks_arity() {
    let source = "(sada ((h (muhe (f) (f 1))))) (h (muhe (x y) (celi x y)))";
    let err = eval_vm_result(source).expect_err("expected tail arity error");
    assert!(err.contains("arity mismatch"), "unexpected error: {err}");
}



