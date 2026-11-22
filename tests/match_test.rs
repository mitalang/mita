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
fn literal_clauses_match_atoms() {
    assert_eq!(
        eval_vm("(tigadala 2 (1 'one) (2 'two) (else 'other))"),
        "two"
    );
    assert_eq!(
        eval_vm("(tigadala \"b\" (\"a\" 1) (\"b\" 2) (else 3))"),
        "2"
    );
    assert_eq!(
        eval_vm("(tigadala #\\a (#\\a 'a) (#\\b 'b))"),
        "a"
    );
    assert_eq!(
        eval_vm("(tigadala 1.5 (1.5 'float) (else 'other))"),
        "float"
    );
    assert_eq!(eval_vm("(tigadala da (da 1) (nye 2))"), "1");
    assert_eq!(eval_vm("(tigadala nil (nil 1) (else 2))"), "1");
}

#[test]
fn wildcard_and_variable_patterns() {
    assert_eq!(eval_vm("(tigadala 3 (_ 'wild))"), "wild");
    assert_eq!(eval_vm("(tigadala 9 ((? n) (celi n 1)))"), "10");
    assert_eq!(eval_vm("(tigadala 4 ((? n) (kuzi n n)))"), "16");
}

#[test]
fn list_dotted_and_nested_patterns() {
    assert_eq!(
        eval_vm("(tigadala '(1 2) (((? a) (? b)) (vector a b)))"),
        "#(1 2)"
    );
    assert_eq!(
        eval_vm("(tigadala '(1 2 3) ((1 . rest) rest))"),
        "(2 3)"
    );
    assert_eq!(eval_vm("(tigadala '(1 . 9) ((1 . rest) rest))"), "9");
    assert_eq!(
        eval_vm("(tigadala '(1 (2 3)) ((1 (? inner)) inner))"),
        "(2 3)"
    );
    assert_eq!(
        eval_vm("(tigadala '(1 2) ((1 2) 'pair) (else 'no))"),
        "pair"
    );
    assert_eq!(
        eval_vm("(tigadala '(1 2) ((1 3) 'no) (else 'fallback))"),
        "fallback"
    );
    assert_eq!(eval_vm("(tigadala '() (() 'empty) (else 'no))"), "empty");
    assert_eq!(
        eval_vm("(tigadala '(1 . 9) ((1 . (? x)) x))"),
        "9"
    );
    assert_eq!(eval_vm("(tigadala 9 ((_ . rest) 'cons))"), "nil");
}

#[test]
fn quoted_symbols_and_lists_match_by_value() {
    assert_eq!(
        eval_vm("(tigadala 'foo ((plata foo) 'yes) (else 'no))"),
        "yes"
    );
    assert_eq!(
        eval_vm("(tigadala '(+ 1 2) ((plata (+ 1 2)) 'yes) (else 'no))"),
        "yes"
    );
    assert_eq!(
        eval_vm("(tigadala '(1 2) ((plata (1 2)) 'yes) (else 'no))"),
        "yes"
    );
}

#[test]
fn else_bare_defaults_and_no_match() {
    assert_eq!(eval_vm("(tigadala 9 (1 'one) 'fallback)"), "fallback");
    assert_eq!(eval_vm("(tigadala 9 (1 'one) (else 'other))"), "other");
    assert_eq!(eval_vm("(tigadala 9 (1 'one) (2 'two))"), "nil");
    assert_eq!(eval_vm("(tigadala 9)"), "nil");
    assert_eq!(eval_vm("(tigadala 9 (1 'one) (else 'a 'b))"), "b");
    assert_eq!(eval_vm("(tigadala 9 (1 'one) (else))"), "nil");
    assert_eq!(eval_vm("(tigadala 9 (plata fallback))"), "fallback");
}

#[test]
fn key_is_evaluated_once() {
    let source = "(movo n 0)
      (tigadala (in (movo n (celi n 1)) 2)
        (1 'one)
        (2 n))";
    assert_eq!(eval_vm(source), "1");
}

#[test]
fn pattern_bindings_are_clause_local() {
    let source = "(movo x 10)
      (tigadala 2
        (1 ((? x) x))
        (2 (celi x 1)))";
    assert_eq!(eval_vm(source), "11");
}

#[test]
fn pattern_bindings_shadow_and_restore() {
    let source = "(movo x 7)
      (in
        (tigadala 1 ((? x) x))
        x)";
    assert_eq!(eval_vm(source), "7");
}

#[test]
fn clause_bodies_can_use_locals_and_functions() {
    let source = "(sada ((twice (muhe (x) (kuzi x 2)))))
      (zido ((k 2))
        (tigadala k
          (1 10)
          (2 (twice k))
          (else 0)))";
    assert_eq!(eval_vm(source), "4");
}

#[test]
fn pattern_bindings_can_be_captured_by_closures() {
    let source = "(movo f (tigadala 9 ((? n) (muhe () n))))
      (f)";
    assert_eq!(eval_vm(source), "9");
}

#[test]
fn clause_bodies_get_tail_calls() {
    let source = "(sada ((loop (muhe (n acc)
      (tigadala n
        (0 acc)
        ((? x) (loop (lata x 1) (celi acc 1))))))))
      (loop 20000 0)";
    assert_eq!(eval_vm(source), "20000");
}

#[test]
fn invalid_match_forms_are_clean_errors() {
    let err = eval_vm_result("(tigadala)").expect_err("expected missing value error");
    assert!(err.contains("tigadala"), "unexpected: {err}");

    let err =
        eval_vm_result("(tigadala 1 ((? 1) 'x))").expect_err("expected bad ? name error");
    assert!(err.contains("tigadala"), "unexpected: {err}");

    let err = eval_vm_result("(tigadala 1 ((? a b c) 'x))")
        .expect_err("expected bad ? arity error");
    assert!(err.contains("tigadala"), "unexpected: {err}");
}
