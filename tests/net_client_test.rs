use std::io::{Read, Write};
use std::net::TcpListener;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;
use std::thread;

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

fn echo_server(request_len: usize) -> (u16, thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = vec![0u8; request_len];
        stream.read_exact(&mut buf).unwrap();
        let request = String::from_utf8_lossy(&buf).into_owned();
        stream.write_all(b"pong").unwrap();
        stream.flush().unwrap();
        request
    });
    (port, handle)
}

fn client_source(connect: &str, port: u16) -> String {
    format!(
        "(movo fd ({connect} \"127.0.0.1\" {port}))
         (movo n (sys_write fd \"ping\"))
         (movo reply (sys_read fd))
         (sys_close fd)
         reply"
    )
}

#[test]
fn sys_connect_round_trip() {
    let (port, server) = echo_server(4);
    assert_eq!(
        eval_vm(&client_source("sys_connect", port)),
        "\"pong\""
    );
    assert_eq!(server.join().unwrap(), "ping");
}

#[test]
fn net_connect_delegates_to_sys_connect() {
    let net = std::fs::read_to_string("odomu/net.mita").unwrap();
    let (port, server) = echo_server(4);
    let source = format!("{}\n{}", net, client_source("net_connect", port));
    assert_eq!(eval_vm(&source), "\"pong\"");
    assert_eq!(server.join().unwrap(), "ping");
}

#[test]
fn refused_connection_is_a_clean_io_error() {
    let port = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let err = eval_vm_result(&format!(
        "(sys_connect \"127.0.0.1\" {})",
        port
    ))
    .expect_err("expected connection error");
    assert!(err.contains("io"), "unexpected: {err}");
}

#[test]
fn connect_errors_are_clean() {
    let err = eval_vm_result("(sys_connect 1 80)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(sys_connect \"127.0.0.1\" 1.5)").expect_err("expected type error");
    assert!(err.contains("type"), "unexpected: {err}");
    let err = eval_vm_result("(sys_connect \"127.0.0.1\" 70000)").expect_err("expected range error");
    assert!(err.contains("range"), "unexpected: {err}");
    let err = eval_vm_result("(sys_connect \"127.0.0.1\")").expect_err("expected arity error");
    assert!(err.contains("arity"), "unexpected: {err}");
}
