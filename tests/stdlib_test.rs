use std::rc::Rc;

use mita::compiler::Compiler;
use mita::vm::builtins::register_all;
use mita::vm::value::Closure;
use mita::vm::VM;
use mita::Parser;

fn parse_source(source: &str) -> Vec<Rc<mita::Expr>> {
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

fn load_file(vm: &mut VM, path: &str) {
    let source = std::fs::read_to_string(path).unwrap();
    let (func, globals) = Compiler::compile_toplevel(&parse_source(&source));
    for (name, value) in globals {
        vm.define_global(&name, value);
    }
    vm.run(Rc::new(Closure {
        func: Rc::new(func),
        upvalues: Vec::new(),
    }));
}

fn eval(vm: &mut VM, source: &str) -> String {
    let (func, globals) = Compiler::compile_toplevel(&parse_source(source));
    for (name, value) in globals {
        vm.define_global(&name, value);
    }
    format!(
        "{}",
        vm.run(Rc::new(Closure {
            func: Rc::new(func),
            upvalues: Vec::new(),
        }))
    )
}

fn new_vm() -> VM {
    let mut vm = VM::new();
    register_all(&mut vm);
    load_file(&mut vm, "odomu.mita");
    vm
}

#[test]
fn multi_list_map_and_fold_right() {
    let mut vm = new_vm();
    assert_eq!(eval(&mut vm, "(sitomo celi '(1 2) '(10 20))"), "(11 22)");
    assert_eq!(
        eval(&mut vm, "(sitomo (muhe (a b c) (celi a (celi b c))) '(1 2) '(10 20) '(100 200))"),
        "(111 222)"
    );
    assert_eq!(
        eval(&mut vm, "(mosiunta (muhe (x acc) (upa x acc)) '(1 2 3) '())"),
        "(1 2 3)"
    );
    assert_eq!(eval(&mut vm, "(sitomo celi '(1 2) '())"), "nil");
}

#[test]
fn take_drop_zip_and_range() {
    let mut vm = new_vm();
    assert_eq!(
        eval(&mut vm, "(tigatakekasi (muhe (x) (aba x 3)) '(1 2 3 4))"),
        "(1 2)"
    );
    assert_eq!(
        eval(&mut vm, "(tigadropkasi (muhe (x) (aba x 3)) '(1 2 3 4))"),
        "(3 4)"
    );
    assert_eq!(eval(&mut vm, "(tigadu '(1 2 3) '(a b))"), "((1 a) (2 b))");
    assert_eq!(eval(&mut vm, "(manitiga 0 5)"), "(0 1 2 3 4)");
    assert_eq!(eval(&mut vm, "(manitiga 5 0 -1)"), "(5 4 3 2 1)");
    assert_eq!(eval(&mut vm, "(manitiga 0 10 2)"), "(0 2 4 6 8)");
    assert_eq!(
        eval(
            &mut vm,
            "(tigamaplawa (muhe (x) (ka (shato (mod x 2) 0) x '())) '(1 2 3 4))"
        ),
        "(2 4)"
    );
}

#[test]
fn string_and_char_helpers() {
    let mut vm = new_vm();
    assert_eq!(eval(&mut vm, "(string-upcase \"Mita λ\")"), "\"MITA Λ\"");
    assert_eq!(eval(&mut vm, "(string-downcase \"MITA Λ\")"), "\"mita λ\"");
    assert_eq!(eval(&mut vm, "(string->list \"ab\")"), "(#\\a #\\b)");
    assert_eq!(eval(&mut vm, "(list->string '(#\\a #\\b))"), "\"ab\"");
    assert_eq!(eval(&mut vm, "(string-append \"a\" \"b\" \"c\")"), "\"abc\"");
    assert_eq!(eval(&mut vm, "(char? #\\a)"), "da");
    assert_eq!(eval(&mut vm, "(char->integer #\\A)"), "65");
    assert_eq!(eval(&mut vm, "(integer->char 66)"), "#\\B");
    assert_eq!(eval(&mut vm, "(char-alphabetic? #\\a)"), "da");
    assert_eq!(eval(&mut vm, "(char-numeric? #\\5)"), "da");
    assert_eq!(eval(&mut vm, "(char-whitespace? #\\space)"), "da");
    assert_eq!(eval(&mut vm, "(char-upper-case? #\\A)"), "da");
    assert_eq!(eval(&mut vm, "(char-lower-case? #\\a)"), "da");
    assert_eq!(eval(&mut vm, "(char-upcase #\\a)"), "#\\A");
    assert_eq!(eval(&mut vm, "(char-downcase #\\A)"), "#\\a");
    assert_eq!(eval(&mut vm, "(sadaberusi char-upcase \"ab\")"), "\"AB\"");
    assert_eq!(
        eval(
            &mut vm,
            "(zido ((n 0)) (in (sadaberudomu (muhe (c) (movo n (celi n 1))) \"abc\") n))"
        ),
        "3"
    );
}

#[test]
fn vector_helpers() {
    let mut vm = new_vm();
    assert_eq!(
        eval(&mut vm, "(vector-map (muhe (x) (celi x 1)) (vector 1 2 3))"),
        "#(2 3 4)"
    );
    assert_eq!(
        eval(&mut vm, "(vector-copy (vector 1 2 3) 1 3)"),
        "#(2 3)"
    );
    assert_eq!(
        eval(&mut vm, "(vector-append (vector 1 2) (vector 3))"),
        "#(1 2 3)"
    );
    assert_eq!(
        eval(
            &mut vm,
            "(zido ((v (vector 1 2))) (in (vector-fill! v 9) v))"
        ),
        "#(9 9)"
    );
    assert_eq!(
        eval(
            &mut vm,
            "(zido ((v (vector 1 2 3)) (acc (vector 0))) (in (vector-for-each (muhe (x) (vector-set! acc 0 (celi (vector-ref acc 0) x))) v) (vector-ref acc 0)))"
        ),
        "6"
    );
}

#[test]
fn cons_atom_predicates() {
    let mut vm = new_vm();
    assert_eq!(eval(&mut vm, "(upasi '(1 2))"), "da");
    assert_eq!(eval(&mut vm, "(upasi '())"), "nye");
    assert_eq!(eval(&mut vm, "(upasi 'x)"), "nye");
    assert_eq!(eval(&mut vm, "(unusi 'x)"), "da");
    assert_eq!(eval(&mut vm, "(tigasi '())"), "da");
    assert_eq!(eval(&mut vm, "(tigasi 'x)"), "nye");
}
