use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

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

fn eval_tree_sexpr(source: &str) -> String {
    let mut context = Context::new(0);
    let mut result = Rc::new(Expr::Nil);
    for expr in parse_all(source) {
        result = context.eval_toplevel(expr);
    }
    result.sexpr_string()
}

fn eval_tree_result(source: &str) -> Result<String, String> {
    match catch_unwind(AssertUnwindSafe(|| eval_tree(source))) {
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

#[test]
fn tree_quasiquote_evaluates_unquote() {
    assert_eq!(eval_tree("`(a ,(celi 1 2))"), "(a 3)");
}

#[test]
fn tree_quasiquote_splices_lists() {
    assert_eq!(
        eval_tree("`(a ,@(upa 1 (upa 2 '())) b)"),
        "(a 1 2 b)"
    );
}

#[test]
fn tree_quasiquote_preserves_nested_forms() {
    assert_eq!(
        eval_tree("`(a `(b ,c))"),
        "(a (platashato (b (nyeplata c))))"
    );
}

#[test]
fn tree_quasiquote_handles_dotted_tail() {
    assert_eq!(eval_tree("(zido ((b 2)) `(a . ,b))"), "(a . 2)");
}

#[test]
fn tree_gensym_returns_distinct_symbols() {
    assert_eq!(eval_tree("(shato (gensym) (gensym))"), "nye");
}

#[test]
fn tree_unquote_outside_quasiquote_errors() {
    let err = eval_tree_result(",a").expect_err("expected nyeplata error");
    assert!(err.contains("nyeplata outside platashato"), "unexpected: {err}");
}

use std::cell::RefCell;

use mita::compiler::{Compiler, MacroEnv, SharedMacros};
use mita::vm::builtins::register_all;
use mita::vm::value::Closure;
use mita::vm::VM;

fn new_vm() -> VM {
    let mut vm = VM::new();
    register_all(&mut vm);
    vm
}

fn run_exprs_shared(vm: &mut VM, exprs: &[Rc<Expr>], macros: SharedMacros) -> String {
    let (func, globals) = Compiler::compile_toplevel_shared(exprs, macros);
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
    let macros = Rc::new(RefCell::new(MacroEnv::new()));
    run_exprs_shared(&mut vm, &parse_all(source), macros)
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

fn eval_vm_lines_shared(lines: &[&str]) -> Vec<String> {
    let mut vm = new_vm();
    let macros = Rc::new(RefCell::new(MacroEnv::new()));
    let mut results = Vec::new();
    for line in lines {
        results.push(run_exprs_shared(
            &mut vm,
            &parse_all(line),
            macros.clone(),
        ));
    }
    results
}

#[test]
fn macro_does_not_evaluate_ignored_argument() {
    assert_eq!(
        eval_vm("(samasada ignore (x) 42) (ignore (gusha unu 0))"),
        "42"
    );
}

#[test]
fn macro_quasiquote_generates_code() {
    let source = "(samasada unless2 (c body) `(ka ,c nye ,body)) \
                  (sada ((f (muhe (x) (unless2 (shato x 0) 99))))) (f 1)";
    assert_eq!(eval_vm(source), "99");
}

#[test]
fn variadic_macro_splices_arguments() {
    let source = "(sada ((tiga (muhe args args)))) \
                  (samasada list2 args `(tiga ,@args)) \
                  (list2 1 2 3)";
    assert_eq!(eval_vm(source), "(1 2 3)");
}

#[test]
fn macro_expands_inside_function_body() {
    let source = "(samasada twice (x) `(celi ,x ,x)) \
                  (sada ((f (muhe (n) (twice n))))) (f 5)";
    assert_eq!(eval_vm(source), "10");
}

#[test]
fn macro_can_call_top_level_sada_helper() {
    let source = "(sada ((tiga (muhe args args)) \
                      (wrap (muhe (c body) (tiga 'ka c 'nye body))))) \
                  (samasada unless3 (c body) (wrap c body)) \
                  (sada ((f (muhe (x) (unless3 (shato x 0) 77))))) (f 1)";
    assert_eq!(eval_vm(source), "77");
}

#[test]
fn recursive_macro_hits_depth_limit() {
    let err = eval_vm_result("(samasada loop (x) `(loop ,x)) (loop 1)")
        .expect_err("expected macro depth error");
    assert!(err.contains("macro expansion too deep"), "unexpected: {err}");
}

#[test]
fn runtime_quasiquote_is_rejected() {
    let err = eval_vm_result("`(1 ,(celi 1 2))").expect_err("expected platashato error");
    assert!(
        err.contains("platashato is only supported in macro definitions"),
        "unexpected: {err}"
    );
}

#[test]
fn macros_persist_across_repl_lines() {
    let results = eval_vm_lines_shared(&["(samasada answer () 42)", "(answer)"]);
    assert_eq!(results[1], "42");
}

#[test]
fn macro_can_use_gensym() {
    let source = "(samasada gen () `(plata ,(gensym))) (shato (gen) (gen))";
    assert_eq!(eval_vm(source), "nye");
}

#[test]
fn macro_cannot_override_special_forms() {
    let err = eval_vm_result("(samasada ka (x) 42) (ka da 1 2)")
        .expect_err("expected reserved-form error");
    assert!(
        err.contains("cannot redefine special form"),
        "unexpected: {err}"
    );
}

#[test]
fn odomu_kasi_short_circuits() {
    let source = format!("{}\n(kasi nye (gusha unu 0))", include_str!("../odomu.mita"));
    assert_eq!(eval_vm(&source), "nye");
}

#[test]
fn odomu_nyekasi_short_circuits() {
    let source = format!("{}\n(nyekasi da (gusha unu 0))", include_str!("../odomu.mita"));
    assert_eq!(eval_vm(&source), "nye");
}

#[test]
fn odomu_kasi_returns_body_value() {
    let source = format!("{}\n(kasi da 99)", include_str!("../odomu.mita"));
    assert_eq!(eval_vm(&source), "99");
}

#[test]
fn odomu_nyekasi_returns_body_value() {
    let source = format!("{}\n(nyekasi nye 99)", include_str!("../odomu.mita"));
    assert_eq!(eval_vm(&source), "99");
}

#[test]
fn macro_with_multiple_body_forms_returns_last() {
    assert_eq!(eval_vm("(samasada m () 1 2) (m)"), "2");
}

#[test]
fn macro_arity_is_checked() {
    let err = eval_vm_result("(samasada one (x) x) (one 1 2)")
        .expect_err("expected macro arity error");
    assert!(err.contains("args mismatch"), "unexpected: {err}");
}

#[test]
fn nested_recursive_macro_hits_depth_limit() {
    let err = eval_vm_result("(samasada nest () `(celi (nest) 1)) (nest)")
        .expect_err("expected nested macro depth error");
    assert!(err.contains("macro expansion too deep"), "unexpected: {err}");
}

#[test]
fn macro_unquote_calls_sada_helper() {
    let source = "(sada ((bump (muhe (x) (celi x unu))))) \
                  (samasada add1 (x) `(celi ,(bump x) unu)) \
                  (add1 3)";
    assert_eq!(eval_vm(source), "5");
}

#[test]
fn macro_recursion_through_lambda_hits_depth_limit() {
    let err = eval_vm_result("(samasada nest () `(muhe () (nest))) (nest)")
        .expect_err("expected macro depth error through lambda");
    assert!(err.contains("macro expansion too deep"), "unexpected: {err}");
}

#[test]
fn macro_can_call_odomu_helpers() {
    let source = format!(
        "{}\n(samasada twice2 (x) (tomo (tiga 'celi) (tiga x x))) \
         (sada ((f (muhe (n) (twice2 n))))) (f 5)",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "10");
}

#[test]
fn macro_cannot_generate_sada() {
    let err = eval_vm_result("(samasada make () '(sada ((f (muhe () 1))))) (make)")
        .expect_err("expected top-level sada error");
    assert!(err.contains("sada must be at top level"), "unexpected: {err}");
}

#[test]
fn tree_quasiquote_preserves_nested_splicing() {
    assert_eq!(
        eval_tree("`(a `(b ,@c))"),
        "(a (platashato (b (nyeplatatomo c))))"
    );
}

#[test]
fn tree_quasiquote_allows_empty_splice() {
    assert_eq!(eval_tree("`(a ,@'() b)"), "(a b)");
}

#[test]
fn tree_quasiquote_rejects_non_list_splice() {
    let err = eval_tree_result("`(a ,@1)").expect_err("expected non-list splice error");
    assert!(
        err.contains("nyeplatatomo: expected list"),
        "unexpected: {err}"
    );
}

#[test]
fn macro_expands_in_zido_binding() {
    assert_eq!(eval_vm("(samasada one () 1) (zido ((x (one))) x)"), "1");
}

#[test]
fn macro_cannot_generate_defmacro() {
    let err = eval_vm_result("(samasada make () '(samasada x (y) y)) (make)")
        .expect_err("expected top-level samasada error");
    assert!(err.contains("samasada must be at top level"), "unexpected: {err}");
}

#[test]
fn macro_can_generate_call_head() {
    let source = "(samasada call1 (f x) `(,f ,x)) \
                  (sada ((id (muhe (x) x)))) \
                  (call1 id 5)";
    assert_eq!(eval_vm(source), "5");
}

#[test]
fn tree_quasiquote_dotted_tail_preserves_nested_quasiquote() {
    assert_eq!(
        eval_tree_sexpr("(zido ((c 5)) `(a . `(b ,c)))"),
        "(a . (platashato . ((b . ((nyeplata . (c . nil)) . nil)) . nil)))"
    );
}

#[test]
fn tree_quasiquote_dotted_tail_preserves_nested_splicing() {
    assert_eq!(
        eval_tree_sexpr("(zido ((c (upa 1 (upa 2 '())))) `(a . `(b ,@c)))"),
        "(a . (platashato . ((b . ((nyeplatatomo . (c . nil)) . nil)) . nil)))"
    );
}

#[test]
fn tree_quasiquote_dotted_tail_nested_unquote() {
    assert_eq!(
        eval_tree_sexpr("(zido ((c 5)) `(a . `(b ,,c)))"),
        "(a . (platashato . ((b . ((nyeplata . (5 . nil)) . nil)) . nil)))"
    );
}

#[test]
fn tree_quasiquote_ignores_string_heads() {
    assert_eq!(
        eval_tree("(zido ((c 5)) (shato (lawa `(\"nyeplata\" c)) \"nyeplata\"))"),
        "da"
    );
    assert_eq!(
        eval_tree("(zido ((c 5)) (shato (lawa `(\"platashato\" (b ,c))) \"platashato\"))"),
        "da"
    );
}

#[test]
fn string_head_does_not_invoke_macro() {
    let err = eval_vm_result("(samasada m (x) 42) (\"m\" 1)")
        .expect_err("expected non-function error");
    assert!(err.contains("expected function"), "unexpected: {err}");
}

#[test]
fn string_head_is_not_a_special_form() {
    let err = eval_vm_result("(\"ka\" da 1 2)").expect_err("expected non-function error");
    assert!(err.contains("expected function"), "unexpected: {err}");
}

#[test]
fn vm_unquote_outside_quasiquote_is_rejected() {
    let err = eval_vm_result("(nyeplata 1)").expect_err("expected nyeplata error");
    assert!(err.contains("nyeplata outside platashato"), "unexpected: {err}");
}

#[test]
fn reserved_names_beyond_ka_are_rejected() {
    let err = eval_vm_result("(samasada zido (x) 42)").expect_err("expected reserved error");
    assert!(
        err.contains("cannot redefine special form"),
        "unexpected: {err}"
    );
}

#[test]
fn failed_macro_expansion_does_not_poison_context() {
    let macros = Rc::new(RefCell::new(MacroEnv::new()));
    let mut vm = new_vm();
    let setup = "(sada ((helper (muhe (x) (celi x unu))))) \
                 (samasada bad (helper) (gusha helper 0))";
    run_exprs_shared(&mut vm, &parse_all(setup), macros.clone());

    let failed = catch_unwind(AssertUnwindSafe(|| {
        run_exprs_shared(&mut vm, &parse_all("(bad 99)"), macros.clone())
    }));
    assert!(failed.is_err(), "bad macro should fail");

    let result = run_exprs_shared(
        &mut vm,
        &parse_all("(samasada m (x) `(celi ,(helper x) unu)) (m 1)"),
        macros.clone(),
    );
    assert_eq!(result, "3");
}

#[test]
fn odomu_kuzitomo_short_circuits() {
    let source = format!("{}\n(kuzitomo nye (gusha unu 0))", include_str!("../odomu.mita"));
    assert_eq!(eval_vm(&source), "nye");
}

#[test]
fn odomu_todo_short_circuits() {
    let source = format!("{}\n(todo da (gusha unu 0))", include_str!("../odomu.mita"));
    assert_eq!(eval_vm(&source), "da");
}

#[test]
fn odomu_kuzitomo_short_circuits_middle() {
    let source = format!(
        "{}\n(kuzitomo da nye (gusha unu 0))",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "nye");
}

#[test]
fn odomu_todo_short_circuits_middle() {
    let source = format!(
        "{}\n(todo nye da (gusha unu 0))",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "da");
}

#[test]
fn odomu_kuzitomo_and_todo_value_results() {
    let odomu = include_str!("../odomu.mita");
    let cases = [
        ("(kuzitomo)", "da"),
        ("(kuzitomo 42)", "42"),
        ("(kuzitomo da 42)", "42"),
        ("(kuzitomo da da)", "da"),
        ("(todo)", "nye"),
        ("(todo 42)", "42"),
        ("(todo nye 42)", "42"),
        ("(todo nye nye 42)", "42"),
        ("(todo nye da)", "da"),
    ];
    for (expr, expected) in cases {
        let source = format!("{}\n{}", odomu, expr);
        assert_eq!(eval_vm(&source), expected, "{expr}");
    }
}

#[test]
fn odomu_kuzitomo_function_remains_a_value() {
    let source = format!(
        "{}\n(movo f kuzitomo) (f da nye)",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "nye");
}

#[test]
fn odomu_kuzitomo_evaluates_short_circuit_operand_once() {
    let source = format!(
        "{}\n(movo n 0) \
         (sada ((bump (muhe () (in (movo n (celi n unu)) nye))))) \
         (in (kuzitomo (bump) (gusha unu 0)) n)",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "1");
}

#[test]
fn odomu_todo_evaluates_short_circuit_operand_once() {
    let source = format!(
        "{}\n(movo n 0) \
         (sada ((bump (muhe () (in (movo n (celi n unu)) da))))) \
         (in (todo (bump) (gusha unu 0)) n)",
        include_str!("../odomu.mita")
    );
    assert_eq!(eval_vm(&source), "1");
}

#[test]
fn macro_binders_do_not_capture_user_names() {
    let source = "(samasada with-temp (body) `(zido ((tmp 9)) ,body)) \
                  (zido ((tmp 1)) (with-temp tmp))";
    assert_eq!(eval_vm(source), "1");
}

#[test]
fn macro_lambda_binders_do_not_capture_user_names() {
    let source = "(samasada with-fn (body) \
                    `(zido ((f (muhe (tmp) (celi tmp ,body)))) (f 1))) \
                  (zido ((tmp 100)) (with-fn tmp))";
    assert_eq!(eval_vm(source), "101");
}

#[test]
fn macro_match_binders_do_not_capture_user_names() {
    let source = "(samasada match-temp (v body) \
                    `(tigadala ,v ((tmp) ,body) (else 0))) \
                  (zido ((tmp 5)) (match-temp '(9) tmp))";
    assert_eq!(eval_vm(source), "5");
}

#[test]
fn macro_unquoted_targets_survive_movo() {
    let source = "(samasada setit (v) `(zido ((v 0)) (movo ,v 42))) \
                  (zido ((x 0)) (in (setit x) x))";
    assert_eq!(eval_vm(source), "42");
}

#[test]
fn macro_introduced_names_are_unique_across_macros() {
    let source = "(samasada m1 () `(zido ((tmp 1)) (m2 tmp))) \
                  (samasada m2 (x) `(zido ((tmp 2)) ,x)) \
                  (m1)";
    assert_eq!(eval_vm(source), "1");
}

#[test]
fn user_supplied_binders_are_not_renamed() {
    let source = "(samasada bind-it (name val body) `(zido ((,name ,val)) ,body)) \
                  (bind-it x 7 x)";
    assert_eq!(eval_vm(source), "7");
}

#[test]
fn macro_binder_is_not_in_scope_in_its_initializer() {
    let source = "(movo x 5) \
                  (samasada m (body) `(zido ((x (celi x 1))) ,body)) \
                  (m x)";
    assert_eq!(eval_vm(source), "5");
}

#[test]
fn macro_destructuring_binders_do_not_capture_user_names() {
    let source = "(samasada with-pair (body) \
                    `(zido (((tmp other) '(1 2))) ,body)) \
                  (zido ((tmp 7)) (with-pair tmp))";
    assert_eq!(eval_vm(source), "7");
}

#[test]
fn macro_keyword_parameters_do_not_capture_user_names() {
    let source = "(samasada kw (body) \
                    `((muhe (&sama tmp) ,body) &tmp 9)) \
                  (zido ((tmp 1)) (kw tmp))";
    assert_eq!(eval_vm(source), "1");
}

#[test]
fn macro_dotted_formals_stay_variadic() {
    let source = "(samasada make-var () `(muhe (a . rest) (vector a rest))) \
                  ((make-var) 1 2 3)";
    assert_eq!(eval_vm(source), "#(1 (2 3))");
}

#[test]
fn macro_letrec_binders_do_not_capture_user_names() {
    let source = "(samasada with-rec (body) \
                    `(zidokuzi ((tmp (muhe () 9))) ,body)) \
                  (zido ((tmp 1)) (with-rec tmp))";
    assert_eq!(eval_vm(source), "1");
}

#[test]
fn macro_do_binders_do_not_capture_user_names() {
    let source = "(samasada countdown (body) \
                    `(zidodomu ((tmp 2 (lata tmp 1))) \
                       ((shato tmp 0) ,body))) \
                  (zido ((tmp 7)) (countdown tmp))";
    assert_eq!(eval_vm(source), "7");
}

#[test]
fn macro_local_sada_names_do_not_capture_user_names() {
    let source = "(samasada with-local (body) \
                    `(in (sada ((tmp (muhe () 9)))) ,body)) \
                  (zido ((tmp 1)) (with-local tmp))";
    assert_eq!(eval_vm(source), "1");
}

#[test]
fn macro_match_type_binders_do_not_capture_user_names() {
    let source = "(samasada match-any (v body) \
                    `(tigadala ,v ((? tmp) ,body))) \
                  (zido ((tmp 5)) (match-any 9 tmp))";
    assert_eq!(eval_vm(source), "5");
}

#[test]
fn macro_spliced_bindings_are_preserved() {
    let source = "(samasada my-let (bindings body) `(zido (,@bindings) ,body)) \
                  (my-let ((tmp 9)) tmp)";
    assert_eq!(eval_vm(source), "9");
}

#[test]
fn macro_spliced_bindings_do_not_mix_with_introduced_binders() {
    let source = "(samasada my-let (bindings body) \
                    `(zido ((tmp 1) ,@bindings) ,body)) \
                  (zido ((tmp 5)) (my-let ((tmp 9)) tmp))";
    assert_eq!(eval_vm(source), "9");
}

#[test]
fn macro_spliced_match_clauses_are_preserved() {
    let source = "(samasada matcher (v clauses) `(tigadala ,v ,@clauses)) \
                  (matcher 2 ((1 'one) (2 'two)))";
    assert_eq!(eval_vm(source), "two");
}

#[test]
fn macro_underscore_binders_do_not_capture_user_names() {
    let source = "(samasada with-ignore (body) `(zido ((_ 9)) ,body)) \
                  (zido ((_ 1)) (with-ignore _))";
    assert_eq!(eval_vm(source), "1");
}
