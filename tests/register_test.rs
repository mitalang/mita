use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use mita::compiler::Compiler;
use mita::vm::builtins::register_all;
use mita::vm::value::{Closure, Value};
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
fn sequential_forms_reuse_temporaries() {
    let mut source = String::from("(in");
    for _ in 0..200 {
        source.push_str(" 1");
    }
    source.push(')');
    assert_eq!(eval_vm(&source), "1");
}

#[test]
fn deeply_nested_expressions_spill_instead_of_failing() {
    let mut source = String::from("0");
    for _ in 0..500 {
        source = format!("(celi 1 {})", source);
    }
    assert_eq!(eval_vm(&source), "500");

    let mut source = String::from("0");
    for _ in 0..500 {
        source = format!("(celi {} 1)", source);
    }
    assert_eq!(eval_vm(&source), "500");
}

#[test]
fn deep_nesting_keeps_left_to_right_value_order() {
    let mut nested = String::from("0");
    for _ in 0..200 {
        nested = format!("(celi (in (movo n (celi n 1)) 1) {})", nested);
    }
    let source = format!("(movo n 0)\n(in\n {}\n (celi n 0))", nested);
    assert_eq!(eval_vm(&source), "200");
}

#[test]
fn deeply_nested_control_flow_reuses_registers() {
    let mut source = String::from("0");
    for _ in 0..300 {
        source = format!("(ka da 1 {})", source);
    }
    assert_eq!(eval_vm(&source), "1");

    let mut source = String::from("0");
    for _ in 0..300 {
        source = format!("(dala (nye 1) (else {}))", source);
    }
    assert_eq!(eval_vm(&source), "0");
}

#[test]
fn deeply_nested_case_and_match_reuse_result_registers() {
    let mut source = String::from("0");
    for _ in 0..300 {
        source = format!("(dalasi 1 ((1) {}) (else 0))", source);
    }
    assert_eq!(eval_vm(&source), "0");

    let mut source = String::from("0");
    for _ in 0..300 {
        source = format!("(tigadala 1 (1 {}) (else 0))", source);
    }
    assert_eq!(eval_vm(&source), "0");
}

#[test]
fn long_flat_list_patterns_compile() {
    let n = 200;
    let key = vec!["1"; n].join(" ");
    let pattern = vec!["1"; n].join(" ");
    assert_eq!(
        eval_vm(&format!(
            "(tigadala '({key}) (({pattern}) 'deep) (else 'no))"
        )),
        "deep"
    );
}

#[test]
fn pathological_car_nested_patterns_still_fail_cleanly() {
    let mut pattern = String::from("_");
    for _ in 0..200 {
        pattern = format!("(1 {})", pattern);
    }
    let err = eval_vm_result(&format!(
        "(tigadala '(1 1 1 1) ({pattern} 'deep) (else 'no))"
    ))
    .expect_err("expected register exhaustion");
    assert!(err.contains("registers"), "unexpected: {err}");
}

#[test]
fn calls_with_54_spilled_arguments_keep_values() {
    let args: Vec<String> = (1..=54).map(|n| n.to_string()).collect();
    assert_eq!(
        eval_vm(&format!("(vector {})", args.join(" "))),
        format!(
            "#({})",
            (1..=54)
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(" ")
        )
    );
    assert_eq!(
        eval_vm(&format!("(muhemovo celi {})", args.join(" "))),
        "1485"
    );
}

#[test]
fn odomu_functions_fit_in_the_register_file() {
    let source = std::fs::read_to_string("odomu.mita").unwrap();
    let (func, _) = Compiler::compile_toplevel(&parse_all(&source));
    for value in &func.const_pool {
        if let Value::Closure(closure) = value {
            assert!(
                closure.func.used_regs <= 63,
                "{} uses {} registers",
                closure.func.name,
                closure.func.used_regs
            );
        }
    }
}

#[test]
fn odomu_recursive_functions_run_after_reuse() {
    let odomu = std::fs::read_to_string("odomu.mita").unwrap();
    let source = format!(
        "{}\n(elekasi 'c '(a b c))",
        odomu
    );
    assert_eq!(eval_vm(&source), "2");

}
