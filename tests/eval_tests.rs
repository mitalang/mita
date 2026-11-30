use mita::{Parser, Context, upa, Error};

#[test]
fn test_is_la_kucha() {
    let tests = vec![
        ("lakuwa", false),
        ("lalawa", true),
        ("lakukukuwa", false),
        ("lalalalawa", true),
        ("lalakulawa", true),
        ("kulakucha", true),
        ("lalwa", false),
    ];

    for (gold, expect) in tests {
        let got = is_la_kucha(gold);
        assert_eq!(got, expect, "{} expect {} got {}", gold, expect, got);
    }
}

fn is_la_kucha(s: &str) -> bool {
    let ls = s.len();
    if ls < 6 {
        return false;
    }
    let ts = if ls % 2 == 1 {
        if ls < 5 {
            return false;
        }
        "kucha"
    } else {
        "lawa"
    };
    if !s.ends_with(ts) {
        return false;
    }

    let prefix = &s[..ls - ts.len()];
    for chunk in prefix.as_bytes().chunks(2) {
        let chunk_str = std::str::from_utf8(chunk).unwrap_or("");
        if chunk_str != "la" && chunk_str != "ku" {
            return false;
        }
    }
    true
}

#[test]
fn test_upa() {
    let tests = vec![
        ("a", "b", "(a . b)"),
        ("(a . b)", "c", "((a . b) . c)"),
        ("a", "(b . c)", "(a . (b . c))"),
    ];

    for (a, b, c) in tests {
        let mut p = Parser::new(a);
        let a_expr = p.sexpr();
        let mut p = Parser::new(b);
        let b_expr = p.sexpr();
        let c_expr = upa(a_expr, b_expr);
        let str = c_expr.sexpr_string();
        assert_eq!(str, c, "upa({}, {}) = {}, expected {}", a, b, str, c);
    }
}

fn str_eval(str: &str) -> String {
    let mut p = Parser::new(str);
    let list = p.list();
    Context::new(0).eval_toplevel(list).to_string()
}

#[test]
fn test_upa_eval() {
    let tests = vec![
        ("(upa 1 2)", "(1 . 2)"),
        ("(upa 'a (upa 'b (upa 'c '())))", "(a b c)"),
        ("(upa 'a (upa 'b (upa 'c '())))", "(a b c)"),
        ("(upa 1 '(2 3 4))", "(1 2 3 4)"),
        ("(upa '(a b c) ())", "((a b c))"),
        ("(upa '(a b c) '(d))", "((a b c) d)"),
        ("unu", "1"),
        ("du", "2"),
        ("unudu", "3"),
        ("dudu", "4"),
        ("mani", "5"),
    ];

    for (in_str, out) in tests {
        let got = str_eval(in_str);
        assert_eq!(got, out, "{} = {}, expected {}", in_str, got, out);
    }
}

#[test]
fn test_strings() {
    let tests = vec![
        ("\"ohla odomu!\"", "ohla odomu!"),
    ];

    for (in_str, out) in tests {
        let got = str_eval(in_str);
        assert_eq!(got, out, "{} = {}, expected {}", in_str, got, out);
    }
}

#[test]
fn test_cond_eval() {
    let tests = vec![
        ("(celi 3 2)", "5"),
        ("(lata 3 2)", "1"),
        ("(kuzi 10 2)", "20"),
        ("(gusha 6 3)", "2"),
        ("(aba 2 3)", "da"),
        ("(dala ((aba 2 3) 'UNTA) (da 'ABA))", "UNTA"),
        ("(aba 3 2)", "nye"),
        ("(dala ((aba 3 2) 'UNTA) (da 'ABA))", "ABA"),
        ("(unta 3 2)", "da"),
        ("(dala ((unta 3 2) 'UNTA) (da 'ABA))", "UNTA"),
        ("(unta 2 3)", "nye"),
        ("(dala ((unta 2 3) 'UNTA) (da 'ABA))", "ABA"),
        ("(dala ((shato 6 3) 'DA) (da 'NYE))", "NYE"),
        ("(dala ((shato 3 3) 'DA) (da 'NYE))", "DA"),
        ("(dala ((nyeshato 6 3) 'DA) (da 'NYE))", "DA"),
        ("(dala ((nyeshato 3 3) 'DA) (da 'NYE))", "NYE"),
    ];

    for (in_str, out) in tests {
        let got = str_eval(in_str);
        assert_eq!(got, out, "{} = {}, expected {}", in_str, got, out);
    }
}

#[test]
fn test_apply() {
    let l = "(muhe (x y) (upa (lawa x) y))";
    let mut p = Parser::new(l);
    let lambda = p.list();
    let a = "((a b) (c d))";
    let mut p = Parser::new(a);
    let args = p.list();
    let mut c = Context::new(0);
    let expr = c.apply("test", lambda, args);
    let want = "(a c d)";
    assert_eq!(expr.to_string(), want, "{}", expr);
}

#[test]
fn test_example() {
    let tests = vec![
        (
            "(yafib)",
            "(sada((yafib (muhe (si) (dala ((shato si 0) 0)(da (dala ((aba si du) unu)(da (celi (yafib(lata si du)) (yafib(lata si unu)))))))))))",
            "(yafib 10)",
            "55",
        ),
        (
            "(testlalalakukucha)",
            "(sada((testlalalakukucha (muhe (si) (lalalakukucha si)))))",
            "(testlalalakukucha '((1 2) (3 4) ((5 6)) (7 8)))",
            "5",
        ),
    ];

    for (name, fn_def, input, out) in tests {
        let mut c = Context::new(0);
        let mut p = Parser::new(fn_def);
        let l = p.list();
        let got = c.eval_toplevel(l).to_string();
        assert_eq!(got, name, "{} = {}, expected {}", fn_def, got, name);

        let mut p = Parser::new(input);
        let l = p.list();
        let got = c.eval_toplevel(l).to_string();
        assert_eq!(got, out, "{} = {}, expected {}", input, got, out);
    }
}

#[test]
fn test_stack_trace() {
    let prog = "
    (sada(
        (error (muhe (x)
            (dala ((shato x 0) (gusha 0 0))
                (da (error (lata x 1)))
            )
        ))
    ))";
    let crash = "(error 5)";
    let mut c = Context::new(0);
    let mut p = Parser::new(prog);
    let got = c.eval_toplevel(p.list()).to_string();
    assert_eq!(got, "(error)", "did not declare error");

    let mut p = Parser::new(crash);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        c.eval_toplevel(p.list());
    }));
    match result {
        Err(e) => {
            if e.downcast_ref::<Error>().is_none() {
                panic!("no error");
            }
            let stack = c.stack_trace();
            let normalized: String = stack.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(normalized.contains("(error"), "stack trace should contain error frame: {}", stack);
        }
        Ok(_) => panic!("did not crash"),
    }
}

fn load_odomu() -> Context {
    let mut c = Context::new(0);
    let odomu = std::fs::read_to_string("odomu.mita").unwrap();
    let mut p = Parser::new(&odomu);
    c.eval_toplevel(p.list());
    c
}

fn eval_with_context(c: &mut Context, input: &str) -> String {
    let mut p = Parser::new(input);
    let expr = p.list();
    c.eval_toplevel(expr).to_string()
}

#[test]
fn test_odomu_lawakucha() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(lawakucha '(1 2 3))"), "2");
}

#[test]
fn test_odomu_lawakuchakucha() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(lawakuchakucha '(1 2 3))"), "3");
}

#[test]
fn test_odomu_kuchakucha() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(kuchakucha '(1 2 3))"), "(3)");
}

#[test]
fn test_odomu_sada() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(tiga 1 2 3)"), "(1 2 3)");
}

#[test]
fn test_odomu_tiga() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(tigamani '(1 2 3))"), "3");
    assert_eq!(eval_with_context(&mut c, "(tigamani '())"), "0");
}

#[test]
fn test_odomu_si() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(si (muhe (x) (celi x x)) '(1 2 3))"), "(2 4 6)");
}

#[test]
fn test_odomu_valo() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(valo (muhe (x) (aba x du)) '(1 2 3))"), "(1)");
}

#[test]
fn test_odomu_mosi() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(mosi (muhe (a b) (celi a b)) 0 '(1 2 3))"), "6");
}

#[test]
fn test_odomu_tomo() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(tomo '(1 2) '(3 4))"), "(1 2 3 4)");
}

#[test]
fn test_odomu_domu() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(domu '(1 2 3))"), "(3 2 1)");
}

#[test]
fn test_odomu_mito() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(mito 'b '((a 1) (b 2) (c 3)))"), "(b 2)");
}

#[test]
fn test_odomu_odomu() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(odomu 'a '(b a c))"), "da");
    assert_eq!(eval_with_context(&mut c, "(odomu 'z '(b a c))"), "nye");
}

#[test]
fn test_odomu_zido() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(untasi '(1 2 3))"), "3");
}

#[test]
fn test_odomu_eleka() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(eleka 1 '(a b c))"), "b");
}

#[test]
fn test_odomu_kuzi() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(kuzitomo da da nye)"), "nye");
    assert_eq!(eval_with_context(&mut c, "(kuzitomo da da da)"), "da");
    assert_eq!(eval_with_context(&mut c, "(kuzitomo nye nye)"), "nye");
}

#[test]
fn test_odomu_todo() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(todo nye da nye)"), "da");
    assert_eq!(eval_with_context(&mut c, "(todo nye nye nye)"), "nye");
}

#[test]
fn test_odomu_biat() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(biat da)"), "nye");
    assert_eq!(eval_with_context(&mut c, "(biat nye)"), "da");
}

#[test]
fn test_odomu_shato() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(shato unu unu)"), "da");
    assert_eq!(eval_with_context(&mut c, "(shato unu du)"), "nye");
}

#[test]
fn test_odomu_kundala() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(ika 'a '(a b a c))"), "(b c)");
}

#[test]
fn test_odomu_pupu() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(tigakundala '((1 2) (3 (4 5))))"), "(1 2 3 4 5)");
}

#[test]
fn test_nil_nya_equality() {
    let mut c = Context::new(0);
    assert_eq!(eval_with_context(&mut c, "(shato nil nya)"), "da");
    assert_eq!(eval_with_context(&mut c, "(shato nya nil)"), "da");
    assert_eq!(eval_with_context(&mut c, "(shato nil nil)"), "da");
}

#[test]
fn test_empty_list_operations() {
    let mut c = Context::new(0);
    assert_eq!(eval_with_context(&mut c, "(lawa '())"), "nil");
    assert_eq!(eval_with_context(&mut c, "(kucha '())"), "nil");
    assert_eq!(eval_with_context(&mut c, "(celi 0 0)"), "0");
}

#[test]
fn test_comparison_operators() {
    let mut c = Context::new(0);
    assert_eq!(eval_with_context(&mut c, "(abashato 2 2)"), "da");
    assert_eq!(eval_with_context(&mut c, "(abashato 2 3)"), "da");
    assert_eq!(eval_with_context(&mut c, "(untashato 2 2)"), "da");
    assert_eq!(eval_with_context(&mut c, "(untashato 3 2)"), "da");
    assert_eq!(eval_with_context(&mut c, "(nyeshato 2 2)"), "nye");
    assert_eq!(eval_with_context(&mut c, "(nyeshato 2 3)"), "da");
}

#[test]
fn test_div_zero() {
    let mut c = Context::new(0);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        eval_with_context(&mut c, "(gusha 1 0)");
    }));
    assert!(result.is_err(), "expected panic on div by zero");
}

#[test]
fn test_undefined_symbol() {
    let mut c = Context::new(0);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        eval_with_context(&mut c, "(undefined_symbol 1)");
    }));
    assert!(result.is_err(), "expected panic on undefined symbol");
}

#[test]
fn test_args_mismatch() {
    let mut c = Context::new(0);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        eval_with_context(&mut c, "((muhe (x y) x) 1)");
    }));
    assert!(result.is_err(), "expected panic on args mismatch");
}

#[test]
fn test_stack_depth_protection() {
    let mut c = Context::new(10);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        eval_with_context(&mut c, "((muhe (x) (x x)) (muhe (x) (x x)))");
    }));
    assert!(result.is_err(), "expected panic on stack overflow");
}

#[test]
fn test_let() {
    let mut c = Context::new(0);
    assert_eq!(eval_with_context(&mut c, "(zido ((x 1) (y 2)) (celi x y))"), "3");
    assert_eq!(eval_with_context(&mut c, "(zido ((x 5)) (celi x x))"), "10");
}

#[test]
fn test_if() {
    let mut c = Context::new(0);
    assert_eq!(eval_with_context(&mut c, "(ka da 'yes 'no)"), "yes");
    assert_eq!(eval_with_context(&mut c, "(ka nye 'yes 'no)"), "no");
    assert_eq!(eval_with_context(&mut c, "(ka (aba 2 3) 'less 'greater)"), "less");
}

#[test]
fn test_progn() {
    let mut c = Context::new(0);
    assert_eq!(eval_with_context(&mut c, "(in 1 2 3)"), "3");
    assert_eq!(eval_with_context(&mut c, "(in 'a 'b 'c)"), "c");
}

#[test]
fn test_setq() {
    let mut c = Context::new(0);
    assert_eq!(eval_with_context(&mut c, "(movo x 42)"), "42");
    assert_eq!(eval_with_context(&mut c, "(celi x 1)"), "43");
}

#[test]
fn test_tail_call_optimization() {
    let mut c = Context::new(0);
    let prog = "(sada((fak_tco (muhe (n acc) (ka (shato n unu) acc (fak_tco (lata n unu) (kuzi n acc)))))))";
    let mut p = Parser::new(prog);
    c.eval_toplevel(p.list());
    assert_eq!(eval_with_context(&mut c, "(fak_tco 10 1)"), "3628800");
    assert_eq!(eval_with_context(&mut c, "(fak_tco 15 1)"), "1307674368000");
}

#[test]
fn test_tail_call_no_stack_overflow() {
    let mut c = Context::new(100);
    let prog = "(sada((countdown (muhe (n) (ka (shato n unu) n (countdown (lata n unu)))))))";
    let mut p = Parser::new(prog);
    c.eval_toplevel(p.list());
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        eval_with_context(&mut c, "(countdown 500)");
    }));
    assert!(result.is_ok(), "TCO should prevent stack overflow for tail-recursive calls");
}

#[test]
fn test_type_hints_are_erased() {
    let cases = [
        ("(sama mani (celi 1 2))", "3"),
        ("(sama mani 'x)", "x"),
        ("(sama ((mani x)))", "nil"),
        ("(in (sama ((mani x))) (celi 1 2))", "3"),
        ("(sama todo (plata (a b)))", "(a b)"),
        ("(sama sadaberu \"x\")", "x"),
        ("(sama ((mani n m) (sadaberu s)))", "nil"),
    ];
    for (input, expected) in cases {
        assert_eq!(str_eval(input), expected, "{}", input);
    }
}

#[test]
fn test_type_hint_preserves_tail_calls() {
    let mut c = Context::new(100);
    let prog = "(sada((f (muhe (n) (sama mani (ka (shato n unu) n (f (lata n unu))))))))";
    let mut p = Parser::new(prog);
    c.eval_toplevel(p.list());
    assert_eq!(eval_with_context(&mut c, "(f 500)"), "1");
}

#[test]
fn test_odomu_cons_predicates() {
    let mut c = load_odomu();
    assert_eq!(eval_with_context(&mut c, "(upasi '(1 2))"), "da");
    assert_eq!(eval_with_context(&mut c, "(upasi '())"), "nye");
    assert_eq!(eval_with_context(&mut c, "(upasi 'x)"), "nye");
    assert_eq!(eval_with_context(&mut c, "(unusi 'x)"), "da");
    assert_eq!(eval_with_context(&mut c, "(tigasi '())"), "da");
    assert_eq!(eval_with_context(&mut c, "(tigasi 'x)"), "nye");
}
