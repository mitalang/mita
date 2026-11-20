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
fn float_literal_round_trips() {
    assert_eq!(eval_vm("1.5"), "1.5");
    assert_eq!(eval_vm("0.25"), "0.25");
    assert_eq!(eval_vm("3.0"), "3.0");
}

#[test]
fn float_value_display_is_stable() {
    assert_eq!(eval_vm("(plata 1.5)"), "1.5");
    assert_eq!(eval_vm("(plata 0.125)"), "0.125");
}

#[test]
fn float_equality_is_numeric() {
    assert_eq!(eval_vm("(shato 1.5 1.5)"), "da");
    assert_eq!(eval_vm("(shato 1.5 2.5)"), "nye");
    assert_eq!(eval_vm("(shato 1.5 1)"), "nye");
    assert_eq!(eval_vm("(shato 1 1.5)"), "nye");
    assert_eq!(eval_vm("(nyeshato 1.5 2.5)"), "da");
}

#[test]
fn floats_follow_the_only_da_is_true_rule() {
    // VM/tree truthiness only accepts `da`; numbers (including floats) are
    // falsy in `ka`, exactly like integers.
    assert_eq!(eval_vm("(ka 0.0 1 2)"), "2");
    assert_eq!(eval_vm("(ka 1.5 1 2)"), "2");
    assert_eq!(eval_vm("(ka da 1 2)"), "1");
}

#[test]
fn dotted_pair_still_works_next_to_float_token() {
    assert_eq!(eval_vm("(upa 1 2)"), "(1 . 2)");
}

#[test]
fn mixed_arithmetic_promotes_to_float() {
    assert_eq!(eval_vm("(celi 1.5 2)"), "3.5");
    assert_eq!(eval_vm("(celi 2 1.5)"), "3.5");
    assert_eq!(eval_vm("(lata 5 1.5)"), "3.5");
    assert_eq!(eval_vm("(lata 1.5 5)"), "-3.5");
    assert_eq!(eval_vm("(kuzi 2 1.5)"), "3.0");
    assert_eq!(eval_vm("(gusha 3.0 2)"), "1.5");
    assert_eq!(eval_vm("(gusha 3 2.0)"), "1.5");
}

#[test]
fn integer_arithmetic_stays_integer() {
    assert_eq!(eval_vm("(celi 1 2)"), "3");
    assert_eq!(eval_vm("(kuzi 2 3)"), "6");
    assert_eq!(eval_vm("(gusha 4 2)"), "2");
}

#[test]
fn float_division_by_zero_is_a_clean_error() {
    let err = eval_vm_result("(gusha 1.5 0)").expect_err("expected division error");
    assert!(err.contains("division-by-zero"), "unexpected: {err}");
    let err = eval_vm_result("(gusha 1.5 0.0)").expect_err("expected division error");
    assert!(err.contains("division-by-zero"), "unexpected: {err}");
}

#[test]
fn mixed_numeric_comparison_promotes() {
    assert_eq!(eval_vm("(aba 1 1.5)"), "da");
    assert_eq!(eval_vm("(aba 1.5 1)"), "nye");
    assert_eq!(eval_vm("(unta 2.0 1)"), "da");
    assert_eq!(eval_vm("(abashato 2 2.0)"), "da");
    assert_eq!(eval_vm("(untashato 2 2.0)"), "da");
    assert_eq!(eval_vm("(abashato 2.5 2)"), "nye");
}

#[test]
fn mixed_numeric_equality_promotes() {
    assert_eq!(eval_vm("(shato 1 1.0)"), "da");
    assert_eq!(eval_vm("(shato 1.0 1)"), "da");
    assert_eq!(eval_vm("(shato 1.5 1)"), "nye");
    assert_eq!(eval_vm("(nyeshato 1 1.5)"), "da");
}

#[test]
fn numberp_accepts_floats() {
    assert_eq!(eval_vm("(numberp 1.5)"), "da");
    assert_eq!(eval_vm("(numberp 1)"), "da");
    assert_eq!(eval_vm("(numberp 'x)"), "nye");
}

#[test]
fn numeric_builtins_promote_floats() {
    assert_eq!(eval_vm("(abs (lata 0 1.5))"), "1.5");
    assert_eq!(eval_vm("(abs (lata 0 3))"), "3");
    assert_eq!(eval_vm("(max 1 2.5)"), "2.5");
    assert_eq!(eval_vm("(min 1 2.5)"), "1");
    assert_eq!(eval_vm("(expt 2 3)"), "8");
    assert_eq!(eval_vm("(expt 2.0 3)"), "8.0");
    assert_eq!(eval_vm("(expt 4 0.5)"), "2.0");
}

#[test]
fn rounding_builtins_accept_floats() {
    assert_eq!(eval_vm("(floor 2.7)"), "2.0");
    assert_eq!(eval_vm("(ceiling 2.1)"), "3.0");
    assert_eq!(eval_vm("(truncate 2.9)"), "2.0");
    assert_eq!(eval_vm("(round 2.6)"), "3.0");
    assert_eq!(eval_vm("(round 2.4)"), "2.0");
    assert_eq!(eval_vm("(floor 2)"), "2");
}

#[test]
fn sqrt_handles_floats_and_keeps_the_integer_path() {
    assert_eq!(eval_vm("(sqrt 4)"), "2");
    assert_eq!(eval_vm("(sqrt 4.0)"), "2.0");
    assert_eq!(eval_vm("(aba 1.4 (sqrt 2.0))"), "da");
    assert_eq!(eval_vm("(aba (sqrt 2.0) 1.5)"), "da");
    let err = eval_vm_result("(sqrt (lata 0 1.0))").expect_err("expected domain error");
    assert!(err.contains("negative"), "unexpected: {err}");
}

#[test]
fn sign_predicates_accept_floats() {
    assert_eq!(eval_vm("(zerop 0.0)"), "da");
    assert_eq!(eval_vm("(zerop 1.5)"), "nye");
    assert_eq!(eval_vm("(plusp 0.5)"), "da");
    assert_eq!(eval_vm("(minusp (lata 0 0.5))"), "da");
    assert_eq!(eval_vm("(minusp 0.0)"), "nye");
}

#[test]
fn mod_supports_floats_with_truncated_remainder() {
    assert_eq!(eval_vm("(mod 5 2)"), "1");
    assert_eq!(eval_vm("(mod 5.5 2)"), "1.5");
    assert_eq!(eval_vm("(mod (lata 0 5.5) 2)"), "-1.5");
    let err = eval_vm_result("(mod 5.5 0.0)").expect_err("expected division error");
    assert!(err.contains("division-by-zero"), "unexpected: {err}");
}

#[test]
fn parity_predicates_stay_integer_only() {
    assert_eq!(eval_vm("(evenp 4)"), "da");
    assert_eq!(eval_vm("(oddp 3)"), "da");
    let err = eval_vm_result("(evenp 1.5)").expect_err("expected type error");
    assert!(err.contains("number"), "unexpected: {err}");
}

#[test]
fn variadic_arithmetic_uses_identities() {
    assert_eq!(eval_vm("(celi)"), "0");
    assert_eq!(eval_vm("(celi 5)"), "5");
    assert_eq!(eval_vm("(celi 1 2 3)"), "6");
    assert_eq!(eval_vm("(celi 1 2.5 3)"), "6.5");
    assert_eq!(eval_vm("(kuzi)"), "1");
    assert_eq!(eval_vm("(kuzi 2 3 4)"), "24");
    assert_eq!(eval_vm("(kuzi 2 1.5 2)"), "6.0");
}

#[test]
fn variadic_subtraction_and_division() {
    assert_eq!(eval_vm("(lata 5)"), "-5");
    assert_eq!(eval_vm("(lata 5 1 2)"), "2");
    assert_eq!(eval_vm("(lata 5.0 1 2)"), "2.0");
    assert_eq!(eval_vm("(gusha 4)"), "0.25");
    assert_eq!(eval_vm("(gusha 8 2 2)"), "2");
    assert_eq!(eval_vm("(gusha 8.0 2 2)"), "2.0");
}

#[test]
fn variadic_arithmetic_arity_errors_are_clean() {
    let err = eval_vm_result("(lata)").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
    let err = eval_vm_result("(gusha)").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}

#[test]
fn division_by_zero_anywhere_in_a_fold_is_clean() {
    let err = eval_vm_result("(gusha 8 0 2)").expect_err("expected division error");
    assert!(err.contains("division-by-zero"), "unexpected: {err}");
    let err = eval_vm_result("(gusha 8 2 0.0)").expect_err("expected division error");
    assert!(err.contains("division-by-zero"), "unexpected: {err}");
}

#[test]
fn variadic_calls_accept_many_arguments() {
    let args = std::iter::repeat("1").take(16).collect::<Vec<_>>().join(" ");
    assert_eq!(eval_vm(&format!("(celi {})", args)), "16");

    let args = std::iter::repeat("1").take(60).collect::<Vec<_>>().join(" ");
    let err = eval_vm_result(&format!("(celi {})", args)).expect_err("expected argc error");
    assert!(err.contains("54"), "unexpected: {err}");
}

#[test]
fn non_numeric_arithmetic_is_still_a_clean_error() {
    let err = eval_vm_result("(celi 1.5 'x)").expect_err("expected type error");
    assert!(err.contains("number"), "unexpected: {err}");
}
