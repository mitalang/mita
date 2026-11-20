use std::env;
use std::io::{self, BufRead, Write};

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() > 1 && args[1] == "build" {
        match mita::backend::build::run_cli(&args[2..]) {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                eprintln!("{}", e);
                std::process::exit(1);
            }
        }
    }

    enum Action {
        File(String),
        Eval(String),
    }

    let mut print_sexpr = false;
    let mut trace_calls = false;
    let mut sandboxed = false;
    let mut do_prompt = true;
    let mut prompt_str = "> ".to_string();
    let mut actions = Vec::new();
    let mut script_args = Vec::new();
    let mut pass_args = false;
    let mut has_eval = false;

    let mut i = 1;
    while i < args.len() {
        if pass_args {
            script_args.push(args[i].clone());
        } else {
            match args[i].as_str() {
                "-sexpr" => print_sexpr = true,
                "-trace" | "--trace" => trace_calls = true,
                "-sandbox" | "--sandbox" => sandboxed = true,
                "-doprompt" => {
                    i += 1;
                    if i < args.len() {
                        do_prompt = match args[i].as_str() {
                            "0" | "false" => false,
                            "1" | "true" => true,
                            _ => true,
                        };
                    }
                }
                "-prompt" => {
                    i += 1;
                    if i < args.len() {
                        prompt_str = args[i].clone();
                    }
                }
                "-e" => {
                    i += 1;
                    if i >= args.len() {
                        eprintln!("mita: -e requires an expression");
                        std::process::exit(2);
                    }
                    actions.push(Action::Eval(args[i].clone()));
                    has_eval = true;
                }
                "-h" | "--help" => {
                    print_usage();
                    std::process::exit(0);
                }
                "-V" | "--version" => {
                    println!("mita {}", env!("CARGO_PKG_VERSION"));
                    std::process::exit(0);
                }
                "--" => pass_args = true,
                file => actions.push(Action::File(file.to_string())),
            }
        }
        i += 1;
    }

    mita::config(print_sexpr);
    std::panic::set_hook(Box::new(|info| {
        if SUPPRESS_EXPECTED_PANIC.with(|flag| flag.get()) {
            return;
        }
        eprintln!("internal panic: {}", info);
    }));

    let mut vm = mita::vm::VM::new();
    mita::vm::builtins::register_all(&mut vm);
    vm.trace_calls = trace_calls;
    vm.sandboxed = sandboxed;
    vm.script_args = script_args;
    let macros = std::rc::Rc::new(std::cell::RefCell::new(
        mita::compiler::MacroEnv::new(),
    ));

    for action in &actions {
        let result = catch_suppressed(|| match action {
            Action::File(file) => load(&mut vm, file, macros.clone()),
            Action::Eval(source) => run_source(&mut vm, source, macros.clone()),
        });
        if let Err(payload) = result {
            report_error(payload, &mut vm);
            std::process::exit(1);
        }
    }

    if has_eval {
        return;
    }

    let stdin = io::stdin();
    let reader = stdin.lock();

    for line in reader.lines() {
        let line = line.unwrap();
        if do_prompt {
            print!("{}", prompt_str);
            io::stdout().flush().unwrap();
        }
        if line.trim().is_empty() {
            continue;
        }
        let result = catch_suppressed(|| {
            let mut parser = mita::Parser::new(&line);
            let mut exprs = Vec::new();
            loop {
                let c = parser.skip_space();
                if c == '\0' {
                    break;
                }
                exprs.push(parser.list());
            }
            let (func, globals) =
                mita::compiler::Compiler::compile_toplevel_shared(&exprs, macros.clone());
            for (name, val) in globals {
                vm.define_global(&name, val);
            }
            let closure = std::rc::Rc::new(mita::vm::value::Closure {
                func: std::rc::Rc::new(func),
                upvalues: Vec::new(),
            });
            let result = vm.run_top(closure);
            println!("{}", result);
        });
        if let Err(e) = result {
            if !report_error(e, &mut vm) {
                break;
            }
        }
    }
}

fn print_usage() {
    println!(
        "usage: mita [options] [file ...] [-- script-args ...]\n\
         \n\
         options:\n\
         \x20 -e <expr>        evaluate an expression, print it, and exit\n\
         \x20 -sexpr           print s-expressions\n\
         \x20 --trace           trace closure calls and returns on stderr\n\
         \x20 --sandbox         disable FFI, shell, filesystem, and sockets\n\
         \x20 -doprompt <0|1>  disable or enable the REPL prompt\n\
         \x20 -prompt <text>   set the REPL prompt\n\
         \x20 -h, --help       show this help\n\
         \x20 -V, --version    show the version"
    );
}

fn load(vm: &mut mita::vm::VM, file: &str, macros: mita::compiler::SharedMacros) {
    let content = std::fs::read_to_string(file).expect("Failed to read file");
    run_source(vm, &content, macros);
}

fn run_source(vm: &mut mita::vm::VM, content: &str, macros: mita::compiler::SharedMacros) {
    let mut parser = mita::Parser::new(content);
    let mut exprs = Vec::new();
    loop {
        match parser.skip_space() {
            '\n' => continue,
            '\0' => break,
            _ => {}
        }
        exprs.push(parser.list());
    }
    let (func, globals) = mita::compiler::Compiler::compile_toplevel_shared(&exprs, macros);
    for (name, val) in globals {
        vm.define_global(&name, val);
    }
    let closure = std::rc::Rc::new(mita::vm::value::Closure {
        func: std::rc::Rc::new(func),
        upvalues: Vec::new(),
    });
    let result = vm.run_top(closure);
    println!("{}", result);
}

thread_local! {
    static SUPPRESS_EXPECTED_PANIC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn catch_suppressed<F, R>(f: F) -> std::thread::Result<R>
where
    F: FnOnce() -> R,
{
    SUPPRESS_EXPECTED_PANIC.with(|flag| flag.set(true));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    SUPPRESS_EXPECTED_PANIC.with(|flag| flag.set(false));
    result
}

fn report_error(payload: Box<dyn std::any::Any + Send>, vm: &mut mita::vm::VM) -> bool {
    if let Some(err) = payload.downcast_ref::<mita::Error>() {
        eprintln!("{}", err.0);
        vm.reset_after_error();
        true
    } else if let Some(err) = payload.downcast_ref::<mita::vm::RuntimeError>() {
        eprintln!("{}: {}", err.kind, err.message);
        vm.reset_after_error();
        true
    } else if payload.downcast_ref::<mita::vm::MitaRaise>().is_some() {
        match mita::vm::error::take_raise_value() {
            Some(value) => eprintln!("uncaught raise: {}", value),
            None => eprintln!("uncaught raise"),
        }
        eprintln!("{}", vm.stack_trace());
        vm.reset_after_error();
        true
    } else if let Some(message) = payload.downcast_ref::<&str>() {
        eprintln!("{}", message);
        vm.reset_after_error();
        true
    } else if let Some(message) = payload.downcast_ref::<String>() {
        eprintln!("{}", message);
        vm.reset_after_error();
        true
    } else if payload.downcast_ref::<mita::EOF>().is_some() {
        false
    } else {
        panic_any(payload);
    }
}

fn panic_any<T: std::any::Any + Send>(x: T) -> ! {
    std::panic::panic_any(x);
}
