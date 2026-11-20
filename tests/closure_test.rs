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

fn eval_vm_lines(lines: &[&str]) -> Vec<String> {
    let mut vm = new_vm();
    let mut results = Vec::new();
    for line in lines {
        results.push(run_exprs(&mut vm, &parse_all(line)));
    }
    results
}

#[test]
fn returns_a_closure_that_captures_a_parameter() {
    let source = "(sada ((make_adder (muhe (n) (muhe (x) (celi x n)))))) \
                  ((make_adder 2) 3)";
    assert_eq!(eval_vm(source), "5");
}

#[test]
fn independent_closures_capture_independent_values() {
    let source = "(sada ((make_adder (muhe (n) (muhe (x) (celi x n)))))) \
                  (zido ((add1 (make_adder 1)) (add2 (make_adder 2))) \
                    (celi (add1 10) (add2 10)))";
    assert_eq!(eval_vm(source), "23");
}

#[test]
fn captures_a_zido_binding() {
    assert_eq!(eval_vm("(zido ((n 10)) ((muhe (x) (celi x n)) 5))"), "15");
}

#[test]
fn captures_multiple_locals() {
    assert_eq!(eval_vm("(zido ((a 1) (b 2)) ((muhe () (celi a b))))"), "3");
}

#[test]
fn nested_closures_capture_grandparent() {
    let source = "(sada ((outer (muhe (a) (muhe (b) (muhe (c) \
                  (celi (celi a b) c))))))) \
                  (((outer 1) 2) 3)";
    assert_eq!(eval_vm(source), "6");
}

#[test]
fn passes_capturing_closure_to_higher_order_function() {
    let source = "(sada ((apply1 (muhe (f x) (f x))))) \
                  (zido ((n 10)) (apply1 (muhe (y) (celi y n)) 5))";
    assert_eq!(eval_vm(source), "15");
}

#[test]
fn captures_a_variadic_rest_parameter() {
    let source = "(sada ((make (muhe args (muhe () args))))) ((make 1 2 3))";
    assert_eq!(eval_vm(source), "(1 2 3)");
}

#[test]
fn stores_a_closure_in_a_global() {
    let source = "(sada ((make_adder (muhe (n) (muhe (x) (celi x n)))))) \
                  (movo add2 (make_adder 2)) (add2 5)";
    assert_eq!(eval_vm(source), "7");
}

#[test]
fn same_closure_can_be_called_multiple_times() {
    let source = "(sada ((make_adder (muhe (n) (muhe (x) (celi x n)))))) \
                  (zido ((add5 (make_adder 5))) (celi (add5 1) (add5 2)))";
    assert_eq!(eval_vm(source), "13");
}

#[test]
fn shadowed_binding_is_captured_at_creation() {
    let source = "(zido ((n 1)) \
                    (in (zido ((n 2)) (movo saved (muhe () n))) \
                        (celi (saved) n)))";
    assert_eq!(eval_vm(source), "3");
}

#[test]
fn later_movo_updates_the_shared_captured_cell() {
    let source = "(zido ((n 1)) \
                    (in (zido ((f (muhe () n))) \
                        (in (movo n 2) (f)))))";
    assert_eq!(eval_vm(source), "2");
}

#[test]
fn sibling_closures_share_the_same_captured_cell() {
    let source = "(sada ((make (muhe () (zido ((n 0)) \
                    (upa (muhe () (in (movo n (celi n unu)) n)) \
                         (upa (muhe () n) '()))))))) \
                  (zido ((pair (make)) \
                         (inc (lawa pair)) \
                         (get (lawa (kucha pair)))) \
                    (in (inc) (inc) (get)))";
    assert_eq!(eval_vm(source), "2");
}

#[test]
fn closure_can_mutate_its_captured_cell() {
    let source = "(sada ((make_counter (muhe () (zido ((n 0)) \
                    (muhe () (in (movo n (celi n unu)) n))))))) \
                  (zido ((c (make_counter))) (celi (c) (c)))";
    assert_eq!(eval_vm(source), "3");
}

#[test]
fn non_capturing_lambda_still_works() {
    let source = "(sada ((twice (muhe (x) (celi x x))))) (twice 5)";
    assert_eq!(eval_vm(source), "10");
}

#[test]
fn closure_created_in_conditional_branch() {
    let source = "(sada ((choose (muhe (n) (ka da (muhe () n) (muhe () 0)))))) \
                  ((choose 7))";
    assert_eq!(eval_vm(source), "7");
}

#[test]
fn closure_survives_across_repl_lines() {
    let results = eval_vm_lines(&[
        "(zido ((n 5)) (movo saved (muhe (x) (celi x n))))",
        "(saved 7)",
    ]);
    assert_eq!(results[1], "12");
}

#[test]
fn grandchild_can_mutate_a_grandparent_capture() {
    let source = "(sada ((outer (muhe () (zido ((n 0)) \
                    (muhe () (muhe () (in (movo n (celi n unu)) n)))))))) \
                  (zido ((mid (outer)) (f (mid))) (celi (f) (f)))";
    assert_eq!(eval_vm(source), "3");
}

#[test]
fn closure_can_update_a_global() {
    let source = "(movo counter 0) \
                  (sada ((make (muhe (n) (muhe () (movo counter (celi counter n))))))) \
                  (movo add2 (make 2)) \
                  (add2) (add2) counter";
    assert_eq!(eval_vm(source), "4");
}

#[test]
fn lexical_binding_wins_over_global() {
    let source = "(movo x 100) (zido ((x 1)) ((muhe () x)))";
    assert_eq!(eval_vm(source), "1");
}

#[test]
fn closure_reads_a_global_that_was_not_captured() {
    let source = "(movo x 100) \
                  (sada ((make (muhe () (muhe () x))))) \
                  ((make))";
    assert_eq!(eval_vm(source), "100");
}

#[test]
fn calls_a_captured_function_by_name() {
    let source = "(sada ((outer (muhe (f) (muhe (x) (f x)))))) \
                  (zido ((double (muhe (y) (kuzi y y)))) \
                    ((outer double) 5))";
    assert_eq!(eval_vm(source), "25");
}

#[test]
fn captured_function_shadows_builtin_in_call_position() {
    let source = "(zido ((celi (muhe (a b) (kuzi a b)))) \
                    ((muhe () (celi du unudu))))";
    assert_eq!(eval_vm(source), "6");
}

#[test]
fn calls_a_captured_function_in_non_tail_position() {
    let source = "(sada ((outer (muhe (f) (muhe (x) (celi (f x) unu)))))) \
                  (zido ((square (muhe (y) (kuzi y y)))) \
                    ((outer square) 4))";
    assert_eq!(eval_vm(source), "17");
}

#[test]
fn captures_function_locals_after_the_function_returns() {
    let source = "(sada ((make (muhe (n) (zido ((m 2)) (muhe () (celi n m))))))) \
                  ((make 1))";
    assert_eq!(eval_vm(source), "3");
}
