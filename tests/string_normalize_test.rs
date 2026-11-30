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

#[test]
fn string_normalize_supports_unicode_forms() {
    assert_eq!(eval_vm("(string-normalize \"e\u{301}\" 'nfc)"), "\"é\"");
    assert_eq!(eval_vm("(string-normalize \"é\" 'nfd)"), "\"e\u{301}\"");
    assert_eq!(eval_vm("(string-normalize \"\u{fb01}\" 'nfkc)"), "\"fi\"");
    assert_eq!(eval_vm("(string-normalize \"é\")"), "\"é\"");
}
