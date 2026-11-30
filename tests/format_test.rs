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
fn format_supports_numeric_and_char_directives() {
    assert_eq!(eval_vm("(format \"~d ~x ~o ~b\" 15 15 15 15)"), "\"15 f 17 1111\"");
    assert_eq!(eval_vm("(format \"~c\" #\\a)"), "\"a\"");
    assert_eq!(eval_vm("(format \"~d\" -3)"), "\"-3\"");
    assert_eq!(eval_vm("(format \"~~ ~a ~s ~%\" 'x \"x\")"), "\"~ x \\\"x\\\" \\n\"");
}

#[test]
fn format_rejects_wrong_argument_types() {
    let mut vm = VM::new();
    register_all(&mut vm);
    let (func, globals) = Compiler::compile_toplevel(&parse_all("(format \"~d\" \"x\")"));
    for (name, value) in globals {
        vm.define_global(&name, value);
    }
    let closure = Rc::new(Closure {
        func: Rc::new(func),
        upvalues: Vec::new(),
    });
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| vm.run(closure)));
    assert!(result.is_err());
}
