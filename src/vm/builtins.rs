use crate::compiler::Compiler;
use crate::expr::{upa, Expr};
use crate::token::{make_tiga, Token, TokenType};
use crate::vm::error::runtime_error;
use crate::vm::exec::{VM, Socket};
use crate::vm::bigint::BigInt;
use crate::vm::value::{
    int_abs, int_rem, make_rational, numeric_add, numeric_cmp, numeric_div, numeric_mul,
    numeric_pair, numeric_sub, Closure, FileOutputPort, HashKey, InputPort, NumericPair,
    OutputPort, StructValue, Value,
};
use std::cell::RefCell;
use std::ffi::{CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

pub fn register_all(vm: &mut VM) {
    vm.register_builtin("celi", builtin_add);
    vm.register_builtin("lata", builtin_sub);
    vm.register_builtin("kuzi", builtin_mul);
    vm.register_builtin("gusha", builtin_div);
    vm.register_builtin("aba", builtin_lt);
    vm.register_builtin("unta", builtin_gt);
    vm.register_builtin("abashato", builtin_le);
    vm.register_builtin("untashato", builtin_ge);
    vm.register_builtin("shato", builtin_eq);
    vm.register_builtin("nyeshato", builtin_ne);
    vm.register_builtin("lawa", builtin_car);
    vm.register_builtin("kucha", builtin_cdr);
    vm.register_builtin("upa", builtin_cons);
    vm.register_builtin("mite", builtin_ffi_exec);
    vm.register_builtin("mite_str", builtin_ffi_exec_str);
    vm.register_builtin("beru", builtin_print);
    vm.register_builtin("sys_listen", builtin_sys_listen);
    vm.register_builtin("sys_accept", builtin_sys_accept);
    vm.register_builtin("sys_read", builtin_sys_read);
    vm.register_builtin("sys_write", builtin_sys_write);
    vm.register_builtin("sys_close", builtin_sys_close);
    vm.register_builtin("sys_http_parse_path", builtin_http_parse_path);
    vm.register_builtin("sys_http_ok", builtin_http_ok);
    vm.register_builtin("sys_http_not_found", builtin_http_not_found);
    vm.register_builtin("sys_http_parse_request", builtin_http_parse_request);
    vm.register_builtin("sys_http_response", builtin_http_response);
    vm.register_builtin("sys_url_decode", builtin_url_decode);
    vm.register_builtin("sys_read_http", builtin_sys_read_http);
    vm.register_builtin("sys_args", builtin_sys_args);
    vm.register_builtin("sys_string_find", builtin_string_find);
    vm.register_builtin("sys_string_length", builtin_string_length);
    vm.register_builtin("sys_string_substr", builtin_string_substr);
    vm.register_builtin("sys_string_concat", builtin_string_concat);
    vm.register_builtin("sys_string_split", builtin_string_split);
    vm.register_builtin("sys_string_replace", builtin_string_replace);
    vm.register_builtin("sys_string_trim", builtin_string_trim);
    vm.register_builtin("mod", builtin_mod);
    vm.register_builtin("abs", builtin_abs);
    vm.register_builtin("max", builtin_max);
    vm.register_builtin("min", builtin_min);
    vm.register_builtin("floor", builtin_floor);
    vm.register_builtin("ceiling", builtin_ceiling);
    vm.register_builtin("truncate", builtin_truncate);
    vm.register_builtin("round", builtin_round);
    vm.register_builtin("expt", builtin_expt);
    vm.register_builtin("sqrt", builtin_sqrt);
    vm.register_builtin("random", builtin_random);
    vm.register_builtin("zerop", builtin_zerop);
    vm.register_builtin("plusp", builtin_plusp);
    vm.register_builtin("minusp", builtin_minusp);
    vm.register_builtin("evenp", builtin_evenp);
    vm.register_builtin("oddp", builtin_oddp);
    vm.register_builtin("numberp", builtin_numberp);
    vm.register_builtin("upasi", builtin_consp);
    vm.register_builtin("unusi", builtin_atom);
    vm.register_builtin("nyasi", builtin_null);
    #[cfg(unix)]
    vm.register_builtin("syscall", builtin_syscall);
    #[cfg(unix)]
    vm.register_builtin("sys_getpid", builtin_sys_getpid);
    #[cfg(unix)]
    vm.register_builtin("sys_getppid", builtin_sys_getppid);
    #[cfg(unix)]
    vm.register_builtin("sys_getuid", builtin_sys_getuid);
    #[cfg(unix)]
    vm.register_builtin("sys_geteuid", builtin_sys_geteuid);
    #[cfg(unix)]
    vm.register_builtin("sys_getgid", builtin_sys_getgid);
    #[cfg(unix)]
    vm.register_builtin("sys_getegid", builtin_sys_getegid);
    #[cfg(unix)]
    vm.register_builtin("sys_kill", builtin_sys_kill);
    #[cfg(unix)]
    vm.register_builtin("sys_raise", builtin_sys_raise);
    vm.register_builtin("sys_exit", builtin_sys_exit);
    #[cfg(unix)]
    vm.register_builtin("sys_sigaction", builtin_sys_sigaction);
    vm.register_builtin("sys_read_file", builtin_read_file);
    vm.register_builtin("sys_file_exists", builtin_file_exists);
    vm.register_builtin("sys_string_ends_with", builtin_string_ends_with);
    vm.register_builtin("sys_log", builtin_sys_log);
    vm.register_builtin("sys_peer_addr", builtin_sys_peer_addr);
    vm.register_builtin("sys_time_clf", builtin_time_clf);
    vm.register_builtin("sys_http_body_length", builtin_http_body_length);
    vm.register_builtin("sys_access_log", builtin_access_log);
    vm.register_builtin("logand", builtin_logand);
    vm.register_builtin("logior", builtin_logior);
    vm.register_builtin("logxor", builtin_logxor);
    vm.register_builtin("lognot", builtin_lognot);
    vm.register_builtin("ash", builtin_ash);
    vm.register_builtin("string_length", builtin_string_length_chars);
    vm.register_builtin("string_ref", builtin_string_ref);
    vm.register_builtin("substring", builtin_substring);
    vm.register_builtin("string=?", builtin_string_eq);
    vm.register_builtin("string->symbol", builtin_string_to_symbol);
    vm.register_builtin("symbol->string", builtin_symbol_to_string);
    vm.register_builtin("number->string", builtin_number_to_string);
    vm.register_builtin("display", builtin_display);
    vm.register_builtin("write", builtin_write);
    vm.register_builtin("format", builtin_format);
    vm.register_builtin("vector", builtin_vector);
    vm.register_builtin("make-vector", builtin_make_vector);
    vm.register_builtin("vector?", builtin_vector_p);
    vm.register_builtin("vector-length", builtin_vector_length);
    vm.register_builtin("vector-ref", builtin_vector_ref);
    vm.register_builtin("vector-set!", builtin_vector_set);
    vm.register_builtin("vector->list", builtin_vector_to_list);
    vm.register_builtin("list->vector", builtin_list_to_vector);
    vm.register_builtin("mitotiga", builtin_make_hash_table);
    vm.register_builtin("mitotigasi", builtin_hash_p);
    vm.register_builtin("mitotigamovo", builtin_hash_set);
    vm.register_builtin("mitotigamito", builtin_hash_ref);
    vm.register_builtin("mitotigamitosi", builtin_hash_has_key);
    vm.register_builtin("mitotigaika", builtin_hash_delete);
    vm.register_builtin("mitotigamani", builtin_hash_count);
    vm.register_builtin("mitotigalawa", builtin_hash_keys);
    vm.register_builtin("mitotigakucha", builtin_hash_values);
    vm.register_builtin("bytes", builtin_bytes);
    vm.register_builtin("make-bytes", builtin_make_bytes);
    vm.register_builtin("bytes?", builtin_bytes_p);
    vm.register_builtin("bytes-length", builtin_bytes_length);
    vm.register_builtin("bytes-ref", builtin_bytes_ref);
    vm.register_builtin("bytes-set!", builtin_bytes_set);
    vm.register_builtin("bytes->list", builtin_bytes_to_list);
    vm.register_builtin("list->bytes", builtin_list_to_bytes);
    vm.register_builtin("make-struct", builtin_make_struct);
    vm.register_builtin("struct?", builtin_struct_p);
    vm.register_builtin("struct-name", builtin_struct_name);
    vm.register_builtin("struct-length", builtin_struct_length);
    vm.register_builtin("struct-ref", builtin_struct_ref);
    vm.register_builtin("struct-set!", builtin_struct_set);
    vm.register_builtin("sys_write_file", builtin_write_file);
    vm.register_builtin("sys_append_file", builtin_append_file);
    vm.register_builtin("sys_delete_file", builtin_delete_file);
    vm.register_builtin("sys_rename_file", builtin_rename_file);
    vm.register_builtin("sys_mkdir", builtin_mkdir);
    vm.register_builtin("sys_is_dir", builtin_is_dir);
    vm.register_builtin("sys_file_size", builtin_file_size);
    vm.register_builtin("sys_list_dir", builtin_list_dir);
    vm.register_builtin("sys_getenv", builtin_getenv);
    vm.register_builtin("sys_setenv", builtin_setenv);
    vm.register_builtin("sys_unsetenv", builtin_unsetenv);
    vm.register_builtin("sys_stdin_read_line", builtin_stdin_read_line);
    vm.register_builtin("sys_system", builtin_system);
    vm.register_builtin("sys_connect", builtin_sys_connect);
    vm.register_builtin("read", builtin_read);
    vm.register_builtin("open-output-string", builtin_open_output_string);
    vm.register_builtin("port?", builtin_port_p);
    vm.register_builtin("write-to", builtin_write_to);
    vm.register_builtin("display-to", builtin_display_to);
    vm.register_builtin("write-string", builtin_write_string);
    vm.register_builtin("get-output-string", builtin_get_output_string);
    vm.register_builtin("close-port", builtin_close_port);
    vm.register_builtin("function-doc", builtin_function_doc);
    vm.register_builtin("error?", builtin_error_p);
    vm.register_builtin("error-kind", builtin_error_kind);
    vm.register_builtin("error-message", builtin_error_message);
    vm.register_builtin("function?", builtin_function_p);
    vm.register_builtin("function-name", builtin_function_name);
    vm.register_builtin("function-arity", builtin_function_arity);
    vm.register_builtin("open-input-string", builtin_open_input_string);
    vm.register_builtin("open-input-file", builtin_open_input_file);
    vm.register_builtin("open-output-file", builtin_open_output_file);
    vm.register_builtin("read-line", builtin_read_line);
    vm.register_builtin("read-char", builtin_read_char);
    vm.register_builtin("apply", builtin_apply);
    vm.register_builtin("eval", builtin_eval);
    vm.register_builtin("values", builtin_values);
    vm.register_builtin("sys_unix_time", builtin_unix_time);
    vm.register_builtin("sys_unix_time_ms", builtin_unix_time_ms);
    vm.register_builtin("sys_sleep_ms", builtin_sleep_ms);
    vm.register_builtin("sys_utc_time", builtin_utc_time);
    vm.register_builtin("json-parse", builtin_json_parse);
    vm.register_builtin("json-stringify", builtin_json_stringify);
    #[cfg(unix)]
    vm.register_builtin("regex-match?", builtin_regex_match);
    #[cfg(unix)]
    vm.register_builtin("regex-find", builtin_regex_find);
    #[cfg(unix)]
    vm.register_builtin("regex-replace", builtin_regex_replace);
    #[cfg(unix)]
    vm.register_builtin("regex-split", builtin_regex_split);
    vm.register_builtin("pupu", builtin_gc);
    vm.register_builtin("pupumani", builtin_gc_count);
    vm.register_builtin("pupumovo", builtin_gc_start);
    vm.register_builtin("pupueleka", builtin_gc_step);
    vm.register_builtin("pupusada", builtin_gc_finish);
    vm.register_builtin("pupukuzi", builtin_gc_parallel);
    vm.register_builtin("pupudomu", builtin_gc_background);
    vm.register_builtin("kw-ref", builtin_kw_ref);
    vm.register_builtin("sys_set_nonblocking", builtin_sys_set_nonblocking);
    #[cfg(unix)]
    vm.register_builtin("sys_wait_readable", builtin_sys_wait_readable);
    #[cfg(unix)]
    #[cfg(unix)]
    vm.register_builtin("sys_read_http_timeout", builtin_sys_read_http_timeout);
    #[cfg(not(unix))]
    {
        for name in [
            "syscall", "sys_getpid", "sys_getppid", "sys_getuid", "sys_geteuid",
            "sys_getgid", "sys_getegid", "sys_kill", "sys_raise", "sys_sigaction",
            "sys_spawn", "sys_waitpid", "sys_wait_readable", "sys_read_http_timeout",
            "regex-match?", "regex-find", "regex-replace", "regex-split", "regex-captures",
        ] {
            vm.register_builtin(name, builtin_platform_unavailable);
        }
    }
    vm.register_builtin("ratio", builtin_ratio);
    vm.register_builtin("rational?", builtin_rational_p);
    vm.register_builtin("numerator", builtin_numerator);
    vm.register_builtin("denominator", builtin_denominator);
    vm.register_builtin("complex", builtin_complex);
    vm.register_builtin("complex?", builtin_complex_p);
    vm.register_builtin("real-part", builtin_real_part);
    vm.register_builtin("imag-part", builtin_imag_part);
    vm.register_builtin("conjugate", builtin_conjugate);
    vm.register_builtin("bigint", builtin_bigint);
    vm.register_builtin("bignum?", builtin_bignum_p);
    #[cfg(unix)]
    vm.register_builtin("string-upcase", builtin_string_upcase);
    vm.register_builtin("string-downcase", builtin_string_downcase);
    vm.register_builtin("string->list", builtin_string_to_list);
    vm.register_builtin("list->string", builtin_list_to_string);
    vm.register_builtin("string-append", builtin_string_append);
    vm.register_builtin("char?", builtin_char_p);
    vm.register_builtin("char->integer", builtin_char_to_integer);
    vm.register_builtin("integer->char", builtin_integer_to_char);
    vm.register_builtin("char-alphabetic?", builtin_char_alphabetic);
    vm.register_builtin("char-numeric?", builtin_char_numeric);
    vm.register_builtin("char-whitespace?", builtin_char_whitespace);
    vm.register_builtin("char-upper-case?", builtin_char_upper_case);
    vm.register_builtin("char-lower-case?", builtin_char_lower_case);
    vm.register_builtin("char-upcase", builtin_char_upcase);
    vm.register_builtin("char-downcase", builtin_char_downcase);
    vm.register_builtin("vector-map", builtin_vector_map);
    vm.register_builtin("vector-for-each", builtin_vector_for_each);
    vm.register_builtin("vector-copy", builtin_vector_copy);
    vm.register_builtin("vector-fill!", builtin_vector_fill);
    vm.register_builtin("vector-append", builtin_vector_append);
    #[cfg(unix)]
    vm.register_builtin("sys_spawn", builtin_sys_spawn);
    #[cfg(unix)]
    vm.register_builtin("sys_waitpid", builtin_sys_waitpid);
    vm.register_builtin("sys_tls_listen", builtin_sys_tls_listen);
    vm.register_builtin("call-with-values", builtin_call_with_values);
    vm.register_builtin("values->list", builtin_values_to_list);
    vm.register_builtin("list->values", builtin_list_to_values);
    vm.register_builtin("values?", builtin_values_p);
    #[cfg(unix)]
    vm.register_builtin("regex-captures", builtin_regex_captures);
    vm.register_builtin("string-normalize", builtin_string_normalize);
}

fn builtin_string_normalize(_vm: &mut VM, args: &[Value]) -> Value {
    if args.is_empty() || args.len() > 2 {
        arity_error("string-normalize", "1 or 2 arguments", args.len());
    }
    let text = expect_string("string-normalize", &args[0]);
    let form = match args.get(1) {
        Some(Value::String(value)) | Some(Value::Symbol(value)) => value.to_string(),
        Some(other) => runtime_error(
            "type",
            format!("string-normalize: expected a form symbol, got {}", other.type_name()),
        ),
        None => "nfc".to_string(),
    };
    use unicode_normalization::UnicodeNormalization;
    let normalized = match form.as_str() {
        "nfc" => text.nfc().collect::<String>(),
        "nfd" => text.nfd().collect::<String>(),
        "nfkc" => text.nfkc().collect::<String>(),
        "nfkd" => text.nfkd().collect::<String>(),
        other => runtime_error(
            "domain",
            format!("string-normalize: unknown form '{}'", other),
        ),
    };
    Value::String(normalized.into())
}

fn builtin_string_find(_vm: &mut VM, args: &[Value]) -> Value {
    let haystack = match &args[0] {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => return Value::Number(-1),
    };
    let needle = match &args[1] {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => return Value::Number(-1),
    };
    match haystack.find(needle) {
        Some(i) => Value::Number(i as i64),
        None => Value::Number(-1),
    }
}

fn builtin_string_length(_vm: &mut VM, args: &[Value]) -> Value {
    let s = match &args[0] {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => return Value::Number(0),
    };
    Value::Number(s.len() as i64)
}

fn builtin_string_substr(_vm: &mut VM, args: &[Value]) -> Value {
    let s = match &args[0] {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => return Value::Nil,
    };
    let start = args[1].as_number() as usize;
    if start >= s.len() {
        return Value::String("".into());
    }
    let end = args.get(2).map(|v| v.as_number() as usize).unwrap_or(s.len());
    let end = end.min(s.len());
    if start >= end {
        return Value::String("".into());
    }
    Value::String(s[start..end].into())
}

fn builtin_string_concat(_vm: &mut VM, args: &[Value]) -> Value {
    let mut result = String::new();
    for arg in args {
        match arg {
            Value::String(s) | Value::Symbol(s) => result.push_str(s),
            Value::Number(n) => result.push_str(&n.to_string()),
            _ => {}
        }
    }
    Value::String(result.into())
}

fn builtin_string_split(_vm: &mut VM, args: &[Value]) -> Value {
    let s = match &args[0] {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => return Value::Nil,
    };
    let delimiter = match &args[1] {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => return Value::Nil,
    };
    let parts: Vec<&str> = s.split(delimiter).collect();
    let mut list = Value::Nil;
    for part in parts.iter().rev() {
        list = Value::Cons(Rc::new((Value::String((*part).into()), list)));
    }
    list
}

fn builtin_string_replace(_vm: &mut VM, args: &[Value]) -> Value {
    let s = match &args[0] {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => return Value::Nil,
    };
    let from = match &args[1] {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => return Value::Nil,
    };
    let to = match &args[2] {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => return Value::Nil,
    };
    Value::String(s.replace(from, to).into())
}

fn builtin_string_trim(_vm: &mut VM, args: &[Value]) -> Value {
    let s = match &args[0] {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => return Value::Nil,
    };
    Value::String(s.trim().into())
}

fn builtin_string_ends_with(_vm: &mut VM, args: &[Value]) -> Value {
    let s = match args.get(0) {
        Some(Value::String(s) | Value::Symbol(s)) => s.as_ref(),
        _ => return Value::Bool(false),
    };
    let suffix = match args.get(1) {
        Some(Value::String(s) | Value::Symbol(s)) => s.as_ref(),
        _ => return Value::Bool(false),
    };
    Value::Bool(s.ends_with(suffix))
}

fn builtin_read_file(_vm: &mut VM, args: &[Value]) -> Value {
    let path = match args.get(0) {
        Some(Value::String(s) | Value::Symbol(s)) => s.as_ref(),
        _ => return Value::Nil,
    };
    match std::fs::read(path) {
        Ok(bytes) => Value::String(String::from_utf8_lossy(&bytes).into_owned().into()),
        Err(_) => Value::Nil,
    }
}

fn builtin_file_exists(_vm: &mut VM, args: &[Value]) -> Value {
    let path = match args.get(0) {
        Some(Value::String(s) | Value::Symbol(s)) => s.as_ref(),
        _ => return Value::Bool(false),
    };
    Value::Bool(std::path::Path::new(path).is_file())
}

fn builtin_sys_args(vm: &mut VM, _args: &[Value]) -> Value {
    let mut list = Value::Nil;
    for arg in vm.script_args.iter().rev() {
        list = Value::Cons(Rc::new((Value::String(arg.clone().into()), list)));
    }
    list
}

#[cfg(unix)]
fn syscall_arg(args: &[Value], index: usize) -> libc::c_long {
    args.get(index)
        .map(|value| value.as_number() as libc::c_long)
        .unwrap_or(0)
}

#[cfg(unix)]
fn builtin_syscall(_vm: &mut VM, args: &[Value]) -> Value {
    if args.is_empty() {
        runtime_error("io", format!("syscall expects at least 1 argument"));
    }
    if args.len() > 7 {
        runtime_error("io", format!("syscall supports at most 7 arguments, got {}", args.len()));
    }
    #[cfg(any(target_os = "linux", target_os = "android"))]
    let nr = args[0].as_number() as libc::c_long;
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    let nr = args[0].as_number() as libc::c_int;
    let result = unsafe {
        libc::syscall(
            nr,
            syscall_arg(args, 1),
            syscall_arg(args, 2),
            syscall_arg(args, 3),
            syscall_arg(args, 4),
            syscall_arg(args, 5),
            syscall_arg(args, 6),
        )
    };
    Value::Number(result as i64)
}

#[cfg(unix)]
fn builtin_sys_getpid(_vm: &mut VM, _args: &[Value]) -> Value {
    Value::Number(unsafe { libc::getpid() } as i64)
}

#[cfg(unix)]
fn builtin_sys_getppid(_vm: &mut VM, _args: &[Value]) -> Value {
    Value::Number(unsafe { libc::getppid() } as i64)
}

#[cfg(unix)]
fn builtin_sys_getuid(_vm: &mut VM, _args: &[Value]) -> Value {
    Value::Number(unsafe { libc::getuid() } as i64)
}

#[cfg(unix)]
fn builtin_sys_geteuid(_vm: &mut VM, _args: &[Value]) -> Value {
    Value::Number(unsafe { libc::geteuid() } as i64)
}

#[cfg(unix)]
fn builtin_sys_getgid(_vm: &mut VM, _args: &[Value]) -> Value {
    Value::Number(unsafe { libc::getgid() } as i64)
}

#[cfg(unix)]
fn builtin_sys_getegid(_vm: &mut VM, _args: &[Value]) -> Value {
    Value::Number(unsafe { libc::getegid() } as i64)
}

#[cfg(unix)]
fn builtin_sys_kill(_vm: &mut VM, args: &[Value]) -> Value {
    let pid = args[0].as_number() as libc::pid_t;
    let sig = args[1].as_number() as libc::c_int;
    let result = unsafe { libc::kill(pid, sig) };
    if result != 0 {
        runtime_error("io", format!("kill failed: errno {}", std::io::Error::last_os_error()));
    }
    Value::Nil
}

#[cfg(unix)]
fn builtin_sys_raise(_vm: &mut VM, args: &[Value]) -> Value {
    let sig = args[0].as_number() as libc::c_int;
    let result = unsafe { libc::raise(sig) };
    if result != 0 {
        runtime_error("io", format!("raise failed: errno {}", std::io::Error::last_os_error()));
    }
    Value::Nil
}

fn builtin_sys_exit(_vm: &mut VM, args: &[Value]) -> Value {
    let code = args[0].as_number() as i32;
    std::process::exit(code)
}

#[cfg(unix)]
fn builtin_sys_sigaction(vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 3 {
        runtime_error("io", format!("sigaction expects 3 arguments"));
    }
    let sig = args[0].as_number() as libc::c_int;
    let disposition = match &args[1] {
        Value::Nil => crate::vm::signal::Disposition::Default,
        Value::Bool(false) => crate::vm::signal::Disposition::Ignore,
        Value::Closure(closure) => crate::vm::signal::Disposition::Handler {
            closure: closure.clone(),
            arity: closure.func.num_params as usize,
        },
        other => runtime_error("io", format!("sigaction: unsupported handler {:?}", other)),
    };
    let flags = args[2].as_number() as libc::c_int;
    let globals = vm.globals_snapshot();
    if let Err(error) = crate::vm::signal::install(sig, disposition, flags, globals) {
        runtime_error("io", format!("sigaction: {}", error));
    }
    Value::Nil
}

#[cfg(not(unix))]
fn builtin_platform_unavailable(_vm: &mut VM, _args: &[Value]) -> Value {
    runtime_error("platform", "this builtin is not supported on this platform")
}

fn compare_numbers(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    numeric_cmp(a, b)
}

fn arity_error(name: &str, expected: &str, got: usize) -> ! {
    runtime_error(
        "arity",
        format!("{}: expected {}, got {}", name, expected, got),
    )
}

fn fold_numeric(args: &[Value], identity: i64, op: fn(&Value, &Value) -> Value) -> Value {
    let mut acc = Value::Number(identity);
    for arg in args {
        acc = op(&acc, arg);
    }
    acc
}

fn builtin_add(_vm: &mut VM, args: &[Value]) -> Value {
    fold_numeric(args, 0, numeric_add)
}

fn builtin_sub(_vm: &mut VM, args: &[Value]) -> Value {
    if args.is_empty() {
        arity_error("lata", "at least 1 argument", 0);
    }
    if args.len() == 1 {
        return numeric_sub(&Value::Number(0), &args[0]);
    }
    let mut acc = args[0].clone();
    for arg in &args[1..] {
        acc = numeric_sub(&acc, arg);
    }
    acc
}

fn builtin_mul(_vm: &mut VM, args: &[Value]) -> Value {
    fold_numeric(args, 1, numeric_mul)
}

fn builtin_div(_vm: &mut VM, args: &[Value]) -> Value {
    if args.is_empty() {
        arity_error("gusha", "at least 1 argument", 0);
    }
    if args.len() == 1 {
        if matches!(args[0], Value::Rational(_, _) | Value::Complex(_, _)) {
            return numeric_div(&Value::Number(1), &args[0]);
        }
        let divisor = args[0].as_f64();
        if divisor == 0.0 {
            runtime_error("division-by-zero", "div 0");
        }
        return Value::Float(1.0 / divisor);
    }
    let mut acc = args[0].clone();
    for arg in &args[1..] {
        acc = numeric_div(&acc, arg);
    }
    acc
}

fn builtin_lt(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(matches!(
        compare_numbers(&args[0], &args[1]),
        Some(std::cmp::Ordering::Less)
    ))
}

fn builtin_gt(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(matches!(
        compare_numbers(&args[0], &args[1]),
        Some(std::cmp::Ordering::Greater)
    ))
}

fn builtin_le(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(matches!(
        compare_numbers(&args[0], &args[1]),
        Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
    ))
}

fn builtin_ge(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(matches!(
        compare_numbers(&args[0], &args[1]),
        Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)
    ))
}

fn builtin_eq(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(values_eq(&args[0], &args[1]))
}

fn builtin_ne(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(!values_eq(&args[0], &args[1]))
}

fn values_eq(a: &Value, b: &Value) -> bool {
    use Value::*;
    match (a, b) {
        (Nil, Nil) => true,
        (Number(a), Number(b)) => a == b,
        (Float(a), Float(b)) => a == b,
        (Rational(a, b), Rational(c, d)) => a == c && b == d,
        (Rational(a, b), Number(c)) | (Number(c), Rational(a, b)) => {
            *a as i128 == *c as i128 * *b as i128
        }
        (Rational(a, b), Float(c)) | (Float(c), Rational(a, b)) => {
            *a as f64 / *b as f64 == *c
        }
        (Complex(ar, ai), Complex(br, bi)) => ar == br && ai == bi,
        (Complex(ar, ai), Number(n)) | (Number(n), Complex(ar, ai)) => {
            *ar == *n as f64 && *ai == 0.0
        }
        (Complex(ar, ai), Float(n)) | (Float(n), Complex(ar, ai)) => {
            *ar == *n && *ai == 0.0
        }
        (Complex(ar, ai), Rational(n, d)) | (Rational(n, d), Complex(ar, ai)) => {
            *ar == *n as f64 / *d as f64 && *ai == 0.0
        }
        (BigInt(a), BigInt(b)) => a == b,
        (BigInt(a), Number(b)) | (Number(b), BigInt(a)) => {
            a.to_i64() == Some(*b)
        }
        (BigInt(a), Float(b)) | (Float(b), BigInt(a)) => a.to_f64() == *b,
        (BigInt(a), Rational(n, d)) | (Rational(n, d), BigInt(a)) => {
            let left = a.to_f64();
            left == *n as f64 / *d as f64
        }
        (BigInt(a), Complex(re, im)) | (Complex(re, im), BigInt(a)) => {
            a.to_f64() == *re && *im == 0.0
        }
        (Char(a), Char(b)) => a == b,
        (Number(a), Float(b)) | (Float(b), Number(a)) => *a as f64 == *b,
        (Bool(a), Bool(b)) => a == b,
        (String(a), String(b)) => a == b,
        (Symbol(a), Symbol(b)) => a == b,
        (Cons(a), Cons(b)) => values_eq(&a.0, &b.0) && values_eq(&a.1, &b.1),
        (Values(a), Values(b)) => {
            a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| values_eq(x, y))
        }
        (Vector(a), Vector(b)) => {
            if Rc::ptr_eq(a, b) {
                return true;
            }
            let a = a.borrow();
            let b = b.borrow();
            a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| values_eq(x, y))
        }
        (HashTable(a), HashTable(b)) => Rc::ptr_eq(a, b),
        (Bytes(a), Bytes(b)) => {
            if Rc::ptr_eq(a, b) {
                return true;
            }
            *a.borrow() == *b.borrow()
        }
        (Struct(a), Struct(b)) => Rc::ptr_eq(a, b),
        (Port(a), Port(b)) => Rc::ptr_eq(a, b),
        (InputPort(a), InputPort(b)) => Rc::ptr_eq(a, b),
        (FileOutputPort(a), FileOutputPort(b)) => Rc::ptr_eq(a, b),
        _ => false,
    }
}

fn builtin_car(_vm: &mut VM, args: &[Value]) -> Value {
    match &args[0] {
        Value::Cons(pair) => pair.0.clone(),
        _ => Value::Nil,
    }
}

fn builtin_cdr(_vm: &mut VM, args: &[Value]) -> Value {
    match &args[0] {
        Value::Cons(pair) => pair.1.clone(),
        _ => Value::Nil,
    }
}

fn car_or_nil(value: &Value) -> Value {
    match value {
        Value::Cons(pair) => pair.0.clone(),
        _ => Value::Nil,
    }
}

fn cdr_or_nil(value: &Value) -> Value {
    match value {
        Value::Cons(pair) => pair.1.clone(),
        _ => Value::Nil,
    }
}

/// Resolve composed selectors such as `lalalakukucha` (car of car of car of
/// cdr of cdr), matching the tree interpreter's `is_la_kucha` convention.
pub(crate) fn lakucha_access(name: &str, value: &Value) -> Option<Value> {
    let len = name.len();
    if len < 6 {
        return None;
    }
    let suffix = if len % 2 == 1 { "kucha" } else { "lawa" };
    if !name.ends_with(suffix) {
        return None;
    }

    let prefix = &name[..len - suffix.len()];
    if prefix.len() % 2 != 0 {
        return None;
    }
    for chunk in prefix.as_bytes().chunks(2) {
        match std::str::from_utf8(chunk) {
            Ok("la") | Ok("ku") => {}
            _ => return None,
        }
    }

    let mut current = if suffix == "kucha" {
        cdr_or_nil(value)
    } else {
        car_or_nil(value)
    };
    for chunk in prefix.as_bytes().chunks(2).rev() {
        current = match std::str::from_utf8(chunk).ok()? {
            "la" => car_or_nil(&current),
            "ku" => cdr_or_nil(&current),
            _ => return None,
        };
    }
    Some(current)
}

fn builtin_cons(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Cons(std::rc::Rc::new((args[0].clone(), args[1].clone())))
}

fn get_lib_and_name<'a>(vm: &'a mut VM, args: &'a [Value]) -> (&'a libloading::Library, &'a str) {
    if args.len() < 2 {
        runtime_error("ffi", format!("mite: expected at least library path and function name"));
    }
    let lib_path = match &args[0] {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => runtime_error("io", format!("mite: expected string library path, got {:?}", args[0])),
    };
    let func_name = match &args[1] {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => runtime_error("io", format!("mite: expected string function name, got {:?}", args[1])),
    };
    let lib = vm.get_library(lib_path)
        .unwrap_or_else(|| runtime_error("ffi", format!("mite: library not found: {}", lib_path)));
    (lib, func_name)
}

fn arg_num(arg: &Value) -> i64 {
    arg.as_number()
}

fn arg_str<'a>(arg: &'a Value) -> &'a str {
    match arg {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => runtime_error("io", format!("mite: expected string argument, got {:?}", arg)),
    }
}

fn builtin_ffi_exec(vm: &mut VM, args: &[Value]) -> Value {
    let (lib, func_name) = get_lib_and_name(vm, args);
    let cargs = &args[2..];

    let result = unsafe {
        match cargs.len() {
            0 => {
                let func: libloading::Symbol<unsafe extern "C" fn() -> i64> = lib
                    .get(func_name.as_bytes())
                    .unwrap_or_else(|e| runtime_error("ffi", format!("mite: symbol not found '{}': {}", func_name, e)));
                func()
            }
            1 => {
                match &cargs[0] {
                    Value::Number(_) => {
                        let func: libloading::Symbol<unsafe extern "C" fn(i64) -> i64> = lib
                            .get(func_name.as_bytes())
                            .unwrap_or_else(|e| runtime_error("ffi", format!("mite: symbol not found '{}': {}", func_name, e)));
                        func(arg_num(&cargs[0]))
                    }
                    Value::String(_) | Value::Symbol(_) => {
                        let s = CString::new(arg_str(&cargs[0])).unwrap();
                        let func: libloading::Symbol<unsafe extern "C" fn(*const std::os::raw::c_char) -> i64> = lib
                            .get(func_name.as_bytes())
                            .unwrap_or_else(|e| runtime_error("ffi", format!("mite: symbol not found '{}': {}", func_name, e)));
                        func(s.as_ptr())
                    }
                    _ => runtime_error("io", format!("mite: unsupported argument type: {:?}", cargs[0])),
                }
            }
            2 => {
                match (&cargs[0], &cargs[1]) {
                    (Value::Number(_), Value::Number(_)) => {
                        let func: libloading::Symbol<unsafe extern "C" fn(i64, i64) -> i64> = lib
                            .get(func_name.as_bytes())
                            .unwrap_or_else(|e| runtime_error("ffi", format!("mite: symbol not found '{}': {}", func_name, e)));
                        func(arg_num(&cargs[0]), arg_num(&cargs[1]))
                    }
                    (Value::Number(_), Value::String(_) | Value::Symbol(_)) => {
                        let s = CString::new(arg_str(&cargs[1])).unwrap();
                        let func: libloading::Symbol<unsafe extern "C" fn(i64, *const std::os::raw::c_char) -> i64> = lib
                            .get(func_name.as_bytes())
                            .unwrap_or_else(|e| runtime_error("ffi", format!("mite: symbol not found '{}': {}", func_name, e)));
                        func(arg_num(&cargs[0]), s.as_ptr())
                    }
                    (Value::String(_) | Value::Symbol(_), Value::Number(_)) => {
                        let s = CString::new(arg_str(&cargs[0])).unwrap();
                        let func: libloading::Symbol<unsafe extern "C" fn(*const std::os::raw::c_char, i64) -> i64> = lib
                            .get(func_name.as_bytes())
                            .unwrap_or_else(|e| runtime_error("ffi", format!("mite: symbol not found '{}': {}", func_name, e)));
                        func(s.as_ptr(), arg_num(&cargs[1]))
                    }
                    (Value::String(_) | Value::Symbol(_), Value::String(_) | Value::Symbol(_)) => {
                        let s1 = CString::new(arg_str(&cargs[0])).unwrap();
                        let s2 = CString::new(arg_str(&cargs[1])).unwrap();
                        let func: libloading::Symbol<unsafe extern "C" fn(*const std::os::raw::c_char, *const std::os::raw::c_char) -> i64> = lib
                            .get(func_name.as_bytes())
                            .unwrap_or_else(|e| runtime_error("ffi", format!("mite: symbol not found '{}': {}", func_name, e)));
                        func(s1.as_ptr(), s2.as_ptr())
                    }
                    _ => runtime_error("io", format!("mite: unsupported argument types: {:?}", cargs)),
                }
            }
            3 => match (&cargs[0], &cargs[1], &cargs[2]) {
                (Value::Number(_), Value::Number(_), Value::Number(_)) => {
                    let func: libloading::Symbol<unsafe extern "C" fn(i64, i64, i64) -> i64> = lib
                        .get(func_name.as_bytes())
                        .unwrap_or_else(|e| runtime_error("ffi", format!("mite: symbol not found '{}': {}", func_name, e)));
                    func(arg_num(&cargs[0]), arg_num(&cargs[1]), arg_num(&cargs[2]))
                }
                _ => runtime_error("io", format!("mite: unsupported argument types: {:?}", cargs)),
            },
            4 => match (&cargs[0], &cargs[1], &cargs[2], &cargs[3]) {
                (Value::Number(_), Value::Number(_), Value::Number(_), Value::Number(_)) => {
                    let func: libloading::Symbol<unsafe extern "C" fn(i64, i64, i64, i64) -> i64> = lib
                        .get(func_name.as_bytes())
                        .unwrap_or_else(|e| runtime_error("ffi", format!("mite: symbol not found '{}': {}", func_name, e)));
                    func(arg_num(&cargs[0]), arg_num(&cargs[1]), arg_num(&cargs[2]), arg_num(&cargs[3]))
                }
                _ => runtime_error("io", format!("mite: unsupported argument types: {:?}", cargs)),
            },
            n => runtime_error("ffi", format!("mite: unsupported argument count: {} (max 4)", n)),
        }
    };

    Value::Number(result)
}

fn builtin_print(_vm: &mut VM, args: &[Value]) -> Value {
    for (i, arg) in args.iter().enumerate() {
        if i > 0 {
            print!(" ");
        }
        print!("{}", arg);
    }
    println!();
    Value::Nil
}

/// Print a plain log line to stdout (strings are not quoted).
fn builtin_sys_log(_vm: &mut VM, args: &[Value]) -> Value {
    let mut line = String::new();
    for (i, arg) in args.iter().enumerate() {
        if i > 0 {
            line.push(' ');
        }
        match arg {
            Value::String(s) | Value::Symbol(s) => line.push_str(s),
            Value::Number(n) => line.push_str(&n.to_string()),
            Value::Bool(b) => line.push_str(if *b { "da" } else { "nye" }),
            Value::Nil => line.push_str("nya"),
            other => line.push_str(&other.to_string()),
        }
    }
    println!("{}", line);
    Value::Nil
}

/// Return the peer IP address of an accepted client socket.
fn builtin_sys_peer_addr(vm: &mut VM, args: &[Value]) -> Value {
    let fd = args[0].as_number();
    match vm.sockets.get(&fd) {
        Some(Socket::Stream(stream)) => match stream.peer_addr() {
            Ok(addr) => Value::String(addr.ip().to_string().into()),
            Err(_) => Value::String("?".into()),
        },
        Some(Socket::TlsStream(stream)) => match stream.stream.peer_addr() {
            Ok(addr) => Value::String(addr.ip().to_string().into()),
            Err(_) => Value::String("?".into()),
        },
        _ => Value::String("?".into()),
    }
}

/// Converts Unix seconds to UTC Y/M/D/H/M/S using the civil-from-days algorithm.
fn utc_parts(seconds: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = seconds.div_euclid(86_400);
    let rem = seconds.rem_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    year += if month <= 2 { 1 } else { 0 };
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;
    (year, month as u32, day as u32, hour as u32, minute as u32, second as u32)
}

/// Current UTC time in Common Log Format, e.g. `17/Nov/2026:15:30:00 +0000`.
fn clf_time() -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let (year, month, day, hour, minute, second) = utc_parts(seconds);
    format!(
        "{:02}/{}/{:04}:{:02}:{:02}:{:02} +0000",
        day,
        MONTHS[(month - 1) as usize],
        year,
        hour,
        minute,
        second
    )
}

fn builtin_time_clf(_vm: &mut VM, _args: &[Value]) -> Value {
    Value::String(clf_time().into())
}

fn http_body_len(response: &str) -> usize {
    let body_start = response
        .find("\r\n\r\n")
        .map(|i| i + 4)
        .or_else(|| response.find("\n\n").map(|i| i + 2))
        .unwrap_or(response.len());
    response.len() - body_start
}

/// Number of body bytes in a complete HTTP response string.
fn builtin_http_body_length(_vm: &mut VM, args: &[Value]) -> Value {
    let response = match args.get(0) {
        Some(Value::String(s) | Value::Symbol(s)) => s.as_ref(),
        _ => return Value::Number(0),
    };
    Value::Number(http_body_len(response) as i64)
}

fn log_field(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s) | Value::Symbol(s)) => s.to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => if *b { "da" } else { "nye" }.to_string(),
        _ => "-".to_string(),
    }
}

/// Write one Common Log Format access line:
/// `host - - [date] "method target version" status bytes`.
fn builtin_access_log(_vm: &mut VM, args: &[Value]) -> Value {
    let peer = log_field(args.get(0));
    let method = log_field(args.get(1));
    let path = log_field(args.get(2));
    let query = log_field(args.get(3));
    let version = log_field(args.get(4));
    let response = log_field(args.get(5));
    let status = response.split_whitespace().nth(1).unwrap_or("-");
    let bytes = http_body_len(&response);
    let target = if query.is_empty() {
        path
    } else {
        format!("{}?{}", path, query)
    };
    let size = if bytes == 0 {
        "-".to_string()
    } else {
        bytes.to_string()
    };
    println!(
        "{} - - [{}] \"{} {} {}\" {} {}",
        peer,
        clf_time(),
        method,
        target,
        version,
        status,
        size
    );
    Value::Nil
}

fn builtin_ffi_exec_str(vm: &mut VM, args: &[Value]) -> Value {
    let (lib, func_name) = get_lib_and_name(vm, args);
    let cargs = &args[2..];

    let ptr = unsafe {
        match cargs.len() {
            0 => {
                let func: libloading::Symbol<unsafe extern "C" fn() -> *const std::os::raw::c_char> = lib
                    .get(func_name.as_bytes())
                    .unwrap_or_else(|e| runtime_error("ffi", format!("mite: symbol not found '{}': {}", func_name, e)));
                func()
            }
            1 => {
                match &cargs[0] {
                    Value::Number(_) => {
                        let func: libloading::Symbol<unsafe extern "C" fn(i64) -> *const std::os::raw::c_char> = lib
                            .get(func_name.as_bytes())
                            .unwrap_or_else(|e| runtime_error("ffi", format!("mite: symbol not found '{}': {}", func_name, e)));
                        func(arg_num(&cargs[0]))
                    }
                    Value::String(_) | Value::Symbol(_) => {
                        let s = CString::new(arg_str(&cargs[0])).unwrap();
                        let func: libloading::Symbol<unsafe extern "C" fn(*const std::os::raw::c_char) -> *const std::os::raw::c_char> = lib
                            .get(func_name.as_bytes())
                            .unwrap_or_else(|e| runtime_error("ffi", format!("mite: symbol not found '{}': {}", func_name, e)));
                        func(s.as_ptr())
                    }
                    _ => runtime_error("io", format!("mite: unsupported argument type: {:?}", cargs[0])),
                }
            }
            2 => {
                match (&cargs[0], &cargs[1]) {
                    (Value::Number(_), Value::Number(_)) => {
                        let func: libloading::Symbol<unsafe extern "C" fn(i64, i64) -> *const std::os::raw::c_char> = lib
                            .get(func_name.as_bytes())
                            .unwrap_or_else(|e| runtime_error("ffi", format!("mite: symbol not found '{}': {}", func_name, e)));
                        func(arg_num(&cargs[0]), arg_num(&cargs[1]))
                    }
                    (Value::Number(_), Value::String(_) | Value::Symbol(_)) => {
                        let s = CString::new(arg_str(&cargs[1])).unwrap();
                        let func: libloading::Symbol<unsafe extern "C" fn(i64, *const std::os::raw::c_char) -> *const std::os::raw::c_char> = lib
                            .get(func_name.as_bytes())
                            .unwrap_or_else(|e| runtime_error("ffi", format!("mite: symbol not found '{}': {}", func_name, e)));
                        func(arg_num(&cargs[0]), s.as_ptr())
                    }
                    (Value::String(_) | Value::Symbol(_), Value::Number(_)) => {
                        let s = CString::new(arg_str(&cargs[0])).unwrap();
                        let func: libloading::Symbol<unsafe extern "C" fn(*const std::os::raw::c_char, i64) -> *const std::os::raw::c_char> = lib
                            .get(func_name.as_bytes())
                            .unwrap_or_else(|e| runtime_error("ffi", format!("mite: symbol not found '{}': {}", func_name, e)));
                        func(s.as_ptr(), arg_num(&cargs[1]))
                    }
                    (Value::String(_) | Value::Symbol(_), Value::String(_) | Value::Symbol(_)) => {
                        let s1 = CString::new(arg_str(&cargs[0])).unwrap();
                        let s2 = CString::new(arg_str(&cargs[1])).unwrap();
                        let func: libloading::Symbol<unsafe extern "C" fn(*const std::os::raw::c_char, *const std::os::raw::c_char) -> *const std::os::raw::c_char> = lib
                            .get(func_name.as_bytes())
                            .unwrap_or_else(|e| runtime_error("ffi", format!("mite: symbol not found '{}': {}", func_name, e)));
                        func(s1.as_ptr(), s2.as_ptr())
                    }
                    _ => runtime_error("io", format!("mite: unsupported argument types: {:?}", cargs)),
                }
            }
            3 => match (&cargs[0], &cargs[1], &cargs[2]) {
                (Value::Number(_), Value::Number(_), Value::Number(_)) => {
                    let func: libloading::Symbol<unsafe extern "C" fn(i64, i64, i64) -> *const std::os::raw::c_char> = lib
                        .get(func_name.as_bytes())
                        .unwrap_or_else(|e| runtime_error("ffi", format!("mite: symbol not found '{}': {}", func_name, e)));
                    func(arg_num(&cargs[0]), arg_num(&cargs[1]), arg_num(&cargs[2]))
                }
                _ => runtime_error("io", format!("mite: unsupported argument types: {:?}", cargs)),
            },
            4 => match (&cargs[0], &cargs[1], &cargs[2], &cargs[3]) {
                (Value::Number(_), Value::Number(_), Value::Number(_), Value::Number(_)) => {
                    let func: libloading::Symbol<unsafe extern "C" fn(i64, i64, i64, i64) -> *const std::os::raw::c_char> = lib
                        .get(func_name.as_bytes())
                        .unwrap_or_else(|e| runtime_error("ffi", format!("mite: symbol not found '{}': {}", func_name, e)));
                    func(arg_num(&cargs[0]), arg_num(&cargs[1]), arg_num(&cargs[2]), arg_num(&cargs[3]))
                }
                _ => runtime_error("io", format!("mite: unsupported argument types: {:?}", cargs)),
            },
            n => runtime_error("ffi", format!("mite_str: unsupported argument count: {} (max 4)", n)),
        }
    };

    if ptr.is_null() {
        Value::Nil
    } else {
        let cstr = unsafe { CStr::from_ptr(ptr) };
        Value::String(cstr.to_string_lossy().into_owned().into())
    }
}

fn builtin_sys_tls_listen(vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 4 {
        arity_error("sys_tls_listen", "exactly 4 arguments", args.len());
    }
    let port = match &args[0] {
        Value::Number(n) => *n as u16,
        Value::String(s) | Value::Symbol(s) => s.parse::<u16>().unwrap_or_else(|_| {
            runtime_error("io", format!("sys_tls_listen: invalid port '{}'", s))
        }),
        _ => runtime_error(
            "io",
            format!("sys_tls_listen: expected port, got {}", args[0].type_name()),
        ),
    };
    let host = expect_string("sys_tls_listen", &args[1]);
    let cert = expect_string("sys_tls_listen", &args[2]);
    let key = expect_string("sys_tls_listen", &args[3]);
    let listener = std::net::TcpListener::bind((host, port)).unwrap_or_else(|err| {
        runtime_error(
            "io",
            format!("sys_tls_listen: failed to bind {}:{}: {}", host, port, err),
        )
    });
    let context = crate::vm::tls::Context::from_files(cert, key)
        .unwrap_or_else(|err| runtime_error("tls", format!("sys_tls_listen: {}", err)));
    let fd = vm.alloc_fd();
    vm.sockets.insert(
        fd,
        Socket::TlsListener(crate::vm::tls::Listener {
            listener,
            context: Rc::new(context),
        }),
    );
    Value::Number(fd)
}

fn builtin_sys_listen(vm: &mut VM, args: &[Value]) -> Value {
    let host = match args.get(1) {
        Some(Value::String(s) | Value::Symbol(s)) => s.as_ref(),
        _ => "0.0.0.0",
    };
    let port = match &args[0] {
        Value::Number(n) => *n as u16,
        Value::String(s) | Value::Symbol(s) => s.parse::<u16>().unwrap_or_else(|_| runtime_error("io", format!("sys_listen: invalid port '{}'", s))),
        _ => runtime_error("io", format!("sys_listen: expected port number or string, got {:?}", args[0])),
    };
    let listener = std::net::TcpListener::bind((host, port))
        .unwrap_or_else(|e| runtime_error("io", format!("sys_listen: failed to bind {}:{}: {}", host, port, e)));
    let fd = vm.alloc_fd();
    vm.sockets.insert(fd, Socket::Listener(listener));
    Value::Number(fd)
}

fn builtin_sys_accept(vm: &mut VM, args: &[Value]) -> Value {
    let fd = args[0].as_number();
    let socket = vm.sockets.remove(&fd)
        .unwrap_or_else(|| runtime_error("io", format!("sys_accept: invalid fd {}", fd)));
    match socket {
        Socket::Listener(listener) => {
            match listener.accept() {
                Ok((stream, _)) => {
                    vm.sockets.insert(fd, Socket::Listener(listener));
                    let client_fd = vm.alloc_fd();
                    vm.sockets.insert(client_fd, Socket::Stream(stream));
                    Value::Number(client_fd)
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    vm.sockets.insert(fd, Socket::Listener(listener));
                    Value::Number(-1)
                }
                Err(e) => {
                    runtime_error("io", format!("sys_accept: failed to accept: {}", e))
                }
            }
        }
        Socket::TlsListener(listener) => {
            match listener.listener.accept() {
                Ok((stream, _)) => match listener.context.accept(&stream) {
                    Ok(tls) => {
                        vm.sockets.insert(fd, Socket::TlsListener(listener));
                        let client_fd = vm.alloc_fd();
                        vm.sockets.insert(client_fd, Socket::TlsStream(tls));
                        Value::Number(client_fd)
                    }
                    Err(err) => {
                        vm.sockets.insert(fd, Socket::TlsListener(listener));
                        let _ = err;
                        Value::Number(-1)
                    }
                },
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    vm.sockets.insert(fd, Socket::TlsListener(listener));
                    Value::Number(-1)
                }
                Err(e) => runtime_error("io", format!("sys_accept: failed to accept: {}", e)),
            }
        }
        _ => runtime_error("io", format!("sys_accept: fd {} is not a listener", fd)),
    }
}

fn builtin_sys_read(vm: &mut VM, args: &[Value]) -> Value {
    let fd = args[0].as_number();
    let socket = vm.sockets.remove(&fd)
        .unwrap_or_else(|| runtime_error("io", format!("sys_read: invalid fd {}", fd)));
    match socket {
        Socket::Stream(mut stream) => {
            use std::io::Read;
            let mut buf = [0u8; 65536];
            let result = match stream.read(&mut buf) {
                Ok(n) if n > 0 => {
                    let s = String::from_utf8_lossy(&buf[..n]);
                    Value::String(s.into_owned().into())
                }
                _ => Value::Nil,
            };
            vm.sockets.insert(fd, Socket::Stream(stream));
            result
        }
        Socket::TlsStream(mut stream) => {
            let mut buf = [0u8; 65536];
            let result = match stream.read(&mut buf) {
                Ok(n) if n > 0 => {
                    let s = String::from_utf8_lossy(&buf[..n]);
                    Value::String(s.into_owned().into())
                }
                _ => Value::Nil,
            };
            vm.sockets.insert(fd, Socket::TlsStream(stream));
            result
        }
        _ => runtime_error("io", format!("sys_read: fd {} is not a stream", fd)),
    }
}

fn builtin_sys_write(vm: &mut VM, args: &[Value]) -> Value {
    let fd = args[0].as_number();
    let data = match &args[1] {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => runtime_error("io", format!("sys_write: expected string data, got {:?}", args[1])),
    };
    let socket = vm.sockets.remove(&fd)
        .unwrap_or_else(|| runtime_error("io", format!("sys_write: invalid fd {}", fd)));
    match socket {
        Socket::Stream(mut stream) => {
            use std::io::Write;
            let result = match stream.write_all(data.as_bytes()) {
                Ok(()) => {
                    let _ = stream.flush();
                    Value::Number(data.len() as i64)
                }
                Err(_) => Value::Number(-1),
            };
            vm.sockets.insert(fd, Socket::Stream(stream));
            result
        }
        Socket::TlsStream(mut stream) => {
            let result = match stream.write_all(data.as_bytes()) {
                Ok(()) => Value::Number(data.len() as i64),
                Err(_) => Value::Number(-1),
            };
            vm.sockets.insert(fd, Socket::TlsStream(stream));
            result
        }
        _ => runtime_error("io", format!("sys_write: fd {} is not a stream", fd)),
    }
}

fn builtin_sys_close(vm: &mut VM, args: &[Value]) -> Value {
    let fd = args[0].as_number();
    if let Some(Socket::TlsStream(mut stream)) = vm.sockets.remove(&fd) {
        stream.shutdown();
    }
    Value::Nil
}

fn builtin_http_parse_path(_vm: &mut VM, args: &[Value]) -> Value {
    let request = match &args[0] {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => return Value::String("/".into()),
    };
    let path = if request.starts_with("GET ") || request.starts_with("POST ") {
        let start = request.find(' ').map(|i| i + 1).unwrap_or(0);
        let end = request[start..].find(' ').map(|i| i + start).unwrap_or(request.len());
        &request[start..end]
    } else {
        "/"
    };
    Value::String(path.into())
}

fn builtin_http_ok(_vm: &mut VM, args: &[Value]) -> Value {
    let body = match &args[0] {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => "",
    };
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    Value::String(response.into())
}

fn builtin_http_not_found(_vm: &mut VM, args: &[Value]) -> Value {
    let body = match &args[0] {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => "",
    };
    let response = format!(
        "HTTP/1.1 404 Not Found\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    Value::String(response.into())
}

fn builtin_http_parse_request(_vm: &mut VM, args: &[Value]) -> Value {
    let raw = match &args[0] {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => return Value::Nil,
    };

    let normalized = raw.replace("\r\n", "\n");
    let (head, body) = match normalized.find("\n\n") {
        Some(i) => (&normalized[..i], &normalized[i + 2..]),
        None => (normalized.as_str(), ""),
    };

    let lines: Vec<&str> = head.split('\n').collect();
    if lines.is_empty() {
        return Value::Nil;
    }

    let first = lines[0];
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let raw_path = parts.next().unwrap_or("/");
    let version = parts.next().unwrap_or("HTTP/1.1");

    let (path, query) = match raw_path.find('?') {
        Some(i) => (&raw_path[..i], &raw_path[i + 1..]),
        None => (raw_path, ""),
    };

    let mut headers = Value::Nil;
    for line in lines.iter().skip(1).rev() {
        if let Some(i) = line.find(':') {
            let key = line[..i].trim();
            let val = line[i + 1..].trim();
            headers = Value::Cons(Rc::new((
                Value::Cons(Rc::new((
                    Value::String(key.into()),
                    Value::String(val.into()),
                ))),
                headers,
            )));
        }
    }

    let mut result = Value::Nil;
    result = Value::Cons(Rc::new((Value::String(body.into()), result)));
    result = Value::Cons(Rc::new((headers, result)));
    result = Value::Cons(Rc::new((Value::String(version.into()), result)));
    result = Value::Cons(Rc::new((Value::String(query.into()), result)));
    result = Value::Cons(Rc::new((Value::String(path.into()), result)));
    result = Value::Cons(Rc::new((Value::String(method.into()), result)));
    result
}

fn builtin_http_response(_vm: &mut VM, args: &[Value]) -> Value {
    let status = match &args[0] {
        Value::Number(n) => *n as u16,
        Value::String(s) | Value::Symbol(s) => s.parse::<u16>().unwrap_or(200),
        _ => 200,
    };
    let body = match args.get(1) {
        Some(Value::String(s) | Value::Symbol(s)) => s.as_ref(),
        _ => "",
    };
    let content_type = match args.get(2) {
        Some(Value::String(s) | Value::Symbol(s)) => s.as_ref(),
        _ => "text/html; charset=utf-8",
    };

    let status_text = match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "Unknown",
    };

    let date = {
        let now = std::time::SystemTime::now();
        let dur = now.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let secs = dur.as_secs() as i64;
        // Simple GMT date formatting for HTTP
        let days = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
        let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        // Days since Unix epoch
        let day_count = (secs / 86400) as usize;
        let day_of_week = days[(day_count + 4) % 7]; // Jan 1 1970 was Thursday
        let year = 1970 + (day_count / 365) as i64;
        let leap_years = (year - 1969) / 4 - (year - 1901) / 100 + (year - 1601) / 400;
        let day_of_year = (day_count as i64 - (year - 1970) * 365 - leap_years) as u64;
        let month_days = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        let mut month = 0;
        let mut day = day_of_year + 1;
        while month < 12 && day > month_days[month] as u64 {
            day -= month_days[month] as u64;
            month += 1;
        }
        let hour = (secs % 86400) / 3600;
        let minute = (secs % 3600) / 60;
        let second = secs % 60;
        format!(
            "Date: {}, {:02} {} {:04} {:02}:{:02}:{:02} GMT",
            day_of_week, day, months[month], year, hour, minute, second
        )
    };

    let response = format!(
        "HTTP/1.1 {} {}\r\n{}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        status,
        status_text,
        date,
        content_type,
        body.len(),
        body
    );
    Value::String(response.into())
}

fn builtin_url_decode(_vm: &mut VM, args: &[Value]) -> Value {
    let input = match &args[0] {
        Value::String(s) | Value::Symbol(s) => s.as_ref(),
        _ => return Value::Nil,
    };

    let mut result = String::new();
    let mut chars = input.chars();
    while let Some(c) = chars.next() {
        if c == '%' {
            let h1 = chars.next();
            let h2 = chars.next();
            if let (Some(a), Some(b)) = (h1, h2) {
                if let Ok(byte) = u8::from_str_radix(&format!("{}{}", a, b), 16) {
                    result.push(byte as char);
                    continue;
                }
            }
            result.push(c);
        } else if c == '+' {
            result.push(' ');
        } else {
            result.push(c);
        }
    }
    Value::String(result.into())
}

fn read_http_payload<R: std::io::Read>(stream: &mut R) -> Value {
    let mut buffer = Vec::new();
    let mut temp = [0u8; 4096];
    loop {
        match stream.read(&mut temp) {
            Ok(0) => break,
            Ok(n) => {
                buffer.extend_from_slice(&temp[..n]);
                if buffer.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let content_length = {
        let buf_str = String::from_utf8_lossy(&buffer);
        if let Some(end) = buf_str.find("\r\n\r\n") {
            let headers = &buf_str[..end];
            headers
                .lines()
                .find_map(|line| {
                    let line = line.to_lowercase();
                    if line.starts_with("content-length:") {
                        line[15..].trim().parse::<usize>().ok()
                    } else {
                        None
                    }
                })
                .unwrap_or(0)
        } else {
            0
        }
    };
    let header_end = buffer
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|p| p + 4)
        .unwrap_or(buffer.len());
    let body_received = buffer.len() - header_end;
    if content_length > body_received {
        let mut remaining = content_length - body_received;
        while remaining > 0 {
            match stream.read(&mut temp) {
                Ok(0) => break,
                Ok(n) => {
                    buffer.extend_from_slice(&temp[..n]);
                    remaining -= n;
                }
                Err(_) => break,
            }
        }
    }
    if buffer.is_empty() {
        Value::Nil
    } else {
        let s = String::from_utf8_lossy(&buffer);
        Value::String(s.into_owned().into())
    }
}

fn builtin_sys_read_http(vm: &mut VM, args: &[Value]) -> Value {
    let fd = args[0].as_number();
    let socket = vm.sockets.remove(&fd)
        .unwrap_or_else(|| runtime_error("io", format!("sys_read_http: invalid fd {}", fd)));
    match socket {
        Socket::Stream(mut stream) => {
            let result = read_http_payload(&mut stream);
            vm.sockets.insert(fd, Socket::Stream(stream));
            result
        }
        Socket::TlsStream(mut stream) => {
            let result = read_http_payload(&mut stream);
            vm.sockets.insert(fd, Socket::TlsStream(stream));
            result
        }
        other => {
            vm.sockets.insert(fd, other);
            runtime_error("io", format!("sys_read_http: fd {} is not a stream", fd))
        }
    }
}

fn builtin_mod(_vm: &mut VM, args: &[Value]) -> Value {
    match numeric_pair(&args[0], &args[1]) {
        NumericPair::Ints(a, b) => {
            if b == 0 {
                runtime_error("division-by-zero", "mod: division by zero");
            }
            Value::Number(int_rem(a, b))
        }
        NumericPair::BigInts(a, b) => match a.div_rem(&b) {
            Ok((_, remainder)) => Value::BigInt(Rc::new(remainder)),
            Err(_) => runtime_error("division-by-zero", "mod: division by zero"),
        },
        NumericPair::Rationals(_, _, _, _) | NumericPair::Complexs(_, _, _, _) => {
            runtime_error("type", "mod: rational/complex remainder is not supported")
        }
        NumericPair::Floats(a, b) => {
            if b == 0.0 {
                runtime_error("division-by-zero", "mod: division by zero");
            }
            Value::Float(a % b)
        }
    }
}

fn builtin_abs(_vm: &mut VM, args: &[Value]) -> Value {
    match &args[0] {
        Value::Number(n) => Value::Number(int_abs(*n)),
        Value::Rational(n, d) => make_rational(int_abs(*n), *d),
        Value::Float(n) => Value::Float(n.abs()),
        Value::Complex(re, im) => Value::Float(re.hypot(*im)),
        Value::BigInt(value) => Value::BigInt(Rc::new(value.abs())),
        Value::Nil => Value::Number(0),
        other => Value::Number(int_abs(other.as_number())),
    }
}

fn builtin_max(_vm: &mut VM, args: &[Value]) -> Value {
    match compare_numbers(&args[0], &args[1]) {
        Some(std::cmp::Ordering::Less) => args[1].clone(),
        Some(_) => args[0].clone(),
        None => args[1].clone(),
    }
}

fn builtin_min(_vm: &mut VM, args: &[Value]) -> Value {
    match compare_numbers(&args[0], &args[1]) {
        Some(std::cmp::Ordering::Greater) => args[1].clone(),
        Some(_) => args[0].clone(),
        None => args[1].clone(),
    }
}

fn round_builtin(value: &Value, int_identity: bool, f: fn(f64) -> f64) -> Value {
    match value {
        Value::Number(n) => {
            if int_identity {
                Value::Number(*n)
            } else {
                Value::Number(f(*n as f64) as i64)
            }
        }
        Value::Rational(n, d) => Value::Number(f(*n as f64 / *d as f64) as i64),
        Value::Float(n) => Value::Float(f(*n)),
        Value::BigInt(value) => Value::BigInt(value.clone()),
        Value::Complex(_, _) => {
            runtime_error("type", "rounding: expected a real number")
        }
        Value::Nil => Value::Number(0),
        other => Value::Number(f(other.as_number() as f64) as i64),
    }
}

fn builtin_floor(_vm: &mut VM, args: &[Value]) -> Value {
    round_builtin(&args[0], true, f64::floor)
}

fn builtin_ceiling(_vm: &mut VM, args: &[Value]) -> Value {
    round_builtin(&args[0], false, f64::ceil)
}

fn builtin_truncate(_vm: &mut VM, args: &[Value]) -> Value {
    round_builtin(&args[0], true, f64::trunc)
}

fn builtin_round(_vm: &mut VM, args: &[Value]) -> Value {
    round_builtin(&args[0], false, f64::round)
}

fn builtin_expt(_vm: &mut VM, args: &[Value]) -> Value {
    match numeric_pair(&args[0], &args[1]) {
        NumericPair::Ints(base, exp) => {
            let result = (base as f64).powf(exp as f64);
            if !result.is_finite()
                || result >= i64::MAX as f64
                || result < i64::MIN as f64
            {
                runtime_error("overflow", "integer overflow in expt");
            }
            Value::Number(result as i64)
        }
        NumericPair::Rationals(an, ad, bn, bd) => {
            Value::Float((an as f64 / ad as f64).powf(bn as f64 / bd as f64))
        }
        NumericPair::Complexs(_, _, _, _) => {
            runtime_error("type", "expt: complex exponents are not supported")
        }
        NumericPair::BigInts(base, exp) => {
            let exponent = exp.to_i64().unwrap_or_else(|| {
                runtime_error("range", "expt: bignum exponent is too large")
            });
            if exponent < 0 || exponent > u32::MAX as i64 {
                runtime_error("range", "expt: unsupported bignum exponent");
            }
            Value::BigInt(Rc::new(base.pow(exponent as u32)))
        }
        NumericPair::Floats(base, exp) => Value::Float(base.powf(exp)),
    }
}

fn builtin_sqrt(_vm: &mut VM, args: &[Value]) -> Value {
    match &args[0] {
        Value::Number(n) => {
            if *n < 0 {
                runtime_error("domain", "sqrt: negative number");
            }
            Value::Number((*n as f64).sqrt() as i64)
        }
        Value::Rational(n, d) => {
            let value = *n as f64 / *d as f64;
            if value < 0.0 {
                runtime_error("domain", "sqrt: negative number");
            }
            Value::Float(value.sqrt())
        }
        Value::Complex(_, _) => {
            runtime_error("type", "sqrt: complex square roots are not supported")
        }
        Value::BigInt(value) => {
            let value = value.to_f64();
            if value < 0.0 {
                runtime_error("domain", "sqrt: negative number");
            }
            Value::Float(value.sqrt())
        }
        Value::Float(n) => {
            if *n < 0.0 {
                runtime_error("domain", "sqrt: negative number");
            }
            Value::Float(n.sqrt())
        }
        Value::Nil => Value::Number(0),
        other => {
            let n = other.as_number();
            if n < 0 {
                runtime_error("domain", "sqrt: negative number");
            }
            Value::Number((n as f64).sqrt() as i64)
        }
    }
}

fn builtin_random(_vm: &mut VM, args: &[Value]) -> Value {
    let limit = args[0].as_number() as i64;
    if limit <= 0 {
        return Value::Number(0);
    }
    use std::time::{SystemTime, UNIX_EPOCH};
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    Value::Number(((seed % limit as u64) as i64).abs())
}

fn sign_matches(value: &Value, pred: fn(std::cmp::Ordering) -> bool) -> bool {
    let ordering = match value {
        Value::Number(n) => Some(n.cmp(&0)),
        Value::Rational(n, _) => Some(n.cmp(&0)),
        Value::Float(n) => n.partial_cmp(&0.0),
        Value::Complex(re, im) => {
            if *re == 0.0 && *im == 0.0 {
                Some(std::cmp::Ordering::Equal)
            } else {
                None
            }
        }
        Value::BigInt(value) => Some(value.cmp_value(&BigInt::zero())),
        Value::Nil => Some(std::cmp::Ordering::Equal),
        other => Some(other.as_number().cmp(&0)),
    };
    matches!(ordering, Some(ordering) if pred(ordering))
}

fn builtin_zerop(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(sign_matches(&args[0], |o| o == std::cmp::Ordering::Equal))
}

fn builtin_plusp(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(sign_matches(&args[0], |o| o == std::cmp::Ordering::Greater))
}

fn builtin_minusp(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(sign_matches(&args[0], |o| o == std::cmp::Ordering::Less))
}

fn builtin_evenp(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(args[0].as_number() % 2 == 0)
}

fn builtin_oddp(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(args[0].as_number() % 2 != 0)
}

fn builtin_numberp(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(args[0].is_numeric())
}

fn builtin_consp(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(matches!(args[0], Value::Cons(_)))
}

fn builtin_atom(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(!matches!(args[0], Value::Cons(_)))
}

fn builtin_null(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(args[0].is_nil())
}

fn fold_bits(args: &[Value], identity: i64, op: fn(i64, i64) -> i64) -> Value {
    let mut acc = identity;
    for arg in args {
        acc = op(acc, arg.as_number());
    }
    Value::Number(acc)
}

fn builtin_logand(_vm: &mut VM, args: &[Value]) -> Value {
    fold_bits(args, -1, |a, b| a & b)
}

fn builtin_logior(_vm: &mut VM, args: &[Value]) -> Value {
    fold_bits(args, 0, |a, b| a | b)
}

fn builtin_logxor(_vm: &mut VM, args: &[Value]) -> Value {
    fold_bits(args, 0, |a, b| a ^ b)
}

fn builtin_lognot(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("lognot", "exactly 1 argument", args.len());
    }
    Value::Number(!args[0].as_number())
}

fn builtin_ash(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("ash", "exactly 2 arguments", args.len());
    }
    let value = args[0].as_number();
    let count = args[1].as_number();
    if count >= 0 {
        if count >= 64 {
            return Value::Number(0);
        }
        Value::Number(value.wrapping_shl(count as u32))
    } else if count <= -64 {
        Value::Number(if value < 0 { -1 } else { 0 })
    } else {
        Value::Number(value >> (-count as u32))
    }
}

fn expect_string<'a>(name: &str, value: &'a Value) -> &'a str {
    match value {
        Value::String(s) => s,
        other => runtime_error(
            "type",
            format!("{}: expected string, got {}", name, other.type_name()),
        ),
    }
}

fn expect_index(name: &str, value: &Value) -> i64 {
    match value {
        Value::Number(n) => *n,
        other => runtime_error(
            "type",
            format!("{}: expected integer index, got {}", name, other.type_name()),
        ),
    }
}

fn char_byte_index(s: &str, n: usize) -> usize {
    s.char_indices().nth(n).map(|(i, _)| i).unwrap_or(s.len())
}

fn builtin_string_length_chars(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("string_length", "exactly 1 argument", args.len());
    }
    let s = expect_string("string_length", &args[0]);
    Value::Number(s.chars().count() as i64)
}

fn builtin_string_ref(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("string_ref", "exactly 2 arguments", args.len());
    }
    let s = expect_string("string_ref", &args[0]);
    let index = expect_index("string_ref", &args[1]);
    let len = s.chars().count() as i64;
    if index < 0 || index >= len {
        runtime_error(
            "index",
            format!("string_ref: index {} out of range for length {}", index, len),
        );
    }
    Value::Char(s.chars().nth(index as usize).unwrap())
}

fn builtin_substring(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 && args.len() != 3 {
        arity_error("substring", "2 or 3 arguments", args.len());
    }
    let s = expect_string("substring", &args[0]);
    let start = expect_index("substring", &args[1]);
    let count = s.chars().count() as i64;
    let end = if args.len() == 3 {
        expect_index("substring", &args[2])
    } else {
        count
    };
    if start < 0 || end < start || end > count {
        runtime_error(
            "index",
            format!(
                "substring: range {}..{} out of bounds for length {}",
                start, end, count
            ),
        );
    }
    let start_byte = char_byte_index(s, start as usize);
    let end_byte = char_byte_index(s, end as usize);
    Value::String(s[start_byte..end_byte].into())
}

fn builtin_string_eq(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() < 2 {
        arity_error("string=?", "at least 2 arguments", args.len());
    }
    let first = expect_string("string=?", &args[0]);
    for arg in &args[1..] {
        let other = expect_string("string=?", arg);
        if first != other {
            return Value::Bool(false);
        }
    }
    Value::Bool(true)
}

fn builtin_string_to_symbol(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("string->symbol", "exactly 1 argument", args.len());
    }
    let s = expect_string("string->symbol", &args[0]);
    Value::Symbol(s.into())
}

fn builtin_symbol_to_string(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("symbol->string", "exactly 1 argument", args.len());
    }
    match &args[0] {
        Value::Symbol(s) => Value::String(s.clone()),
        other => runtime_error(
            "type",
            format!("symbol->string: expected symbol, got {}", other.type_name()),
        ),
    }
}

fn builtin_number_to_string(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("number->string", "exactly 1 argument", args.len());
    }
    match &args[0] {
        Value::Number(n) => Value::String(n.to_string().into()),
        Value::Rational(n, d) => Value::String(format!("{}/{}", n, d).into()),
        Value::Float(n) => Value::String(format!("{:?}", n).into()),
        Value::Complex(re, im) => Value::String(format!("{}{:+}i", re, im).into()),
        Value::BigInt(value) => Value::String(value.to_string().into()),
        other => runtime_error(
            "type",
            format!("number->string: expected number, got {}", other.type_name()),
        ),
    }
}

fn builtin_display(_vm: &mut VM, args: &[Value]) -> Value {
    for (i, arg) in args.iter().enumerate() {
        if i > 0 {
            print!(" ");
        }
        print!("{}", arg.display_string());
    }
    Value::Nil
}

fn builtin_write(_vm: &mut VM, args: &[Value]) -> Value {
    for (i, arg) in args.iter().enumerate() {
        if i > 0 {
            print!(" ");
        }
        print!("{}", arg);
    }
    Value::Nil
}

fn builtin_format(_vm: &mut VM, args: &[Value]) -> Value {
    if args.is_empty() {
        arity_error("format", "at least 1 argument", args.len());
    }
    let control = expect_string("format", &args[0]);
    let values = &args[1..];
    let mut next = 0;
    let mut out = String::new();
    let mut chars = control.chars();
    while let Some(ch) = chars.next() {
        if ch != '~' {
            out.push(ch);
            continue;
        }
        let directive = match chars.next() {
            Some(d) => d,
            None => runtime_error("format", "format: trailing ~ in control string"),
        };
        match directive {
            '~' => out.push('~'),
            '%' => out.push('\n'),
            'a' => {
                let value = values.get(next).unwrap_or(&Value::Nil);
                next += 1;
                out.push_str(&value.display_string());
            }
            's' => {
                let value = values.get(next).unwrap_or(&Value::Nil);
                next += 1;
                out.push_str(&value.to_string());
            }
            'd' | 'x' | 'o' | 'b' => {
                let value = values.get(next).unwrap_or(&Value::Nil);
                next += 1;
                let number = match value {
                    Value::Number(n) => *n,
                    other => runtime_error(
                        "type",
                        format!(
                            "format: ~{} expects an integer, got {}",
                            directive,
                            other.type_name()
                        ),
                    ),
                };
                match directive {
                    'd' => out.push_str(&number.to_string()),
                    'x' => out.push_str(&format!("{:x}", number)),
                    'o' => out.push_str(&format!("{:o}", number)),
                    'b' => out.push_str(&format!("{:b}", number)),
                    _ => unreachable!(),
                }
            }
            'c' => {
                let value = values.get(next).unwrap_or(&Value::Nil);
                next += 1;
                match value {
                    Value::Char(c) => out.push(*c),
                    other => runtime_error(
                        "type",
                        format!("format: ~c expects a char, got {}", other.type_name()),
                    ),
                }
            }
            other => runtime_error(
                "format",
                format!("format: unknown directive ~{}", other),
            ),
        }
    }
    Value::String(out.into())
}

fn expect_vector<'a>(name: &str, value: &'a Value) -> &'a Rc<RefCell<Vec<Value>>> {
    match value {
        Value::Vector(items) => items,
        other => runtime_error(
            "type",
            format!("{}: expected vector, got {}", name, other.type_name()),
        ),
    }
}

fn builtin_vector(_vm: &mut VM, args: &[Value]) -> Value {
    Value::new_vector(args.to_vec())
}

fn builtin_make_vector(_vm: &mut VM, args: &[Value]) -> Value {
    if args.is_empty() || args.len() > 2 {
        arity_error("make-vector", "1 or 2 arguments", args.len());
    }
    let len = expect_index("make-vector", &args[0]);
    if len < 0 {
        runtime_error("index", "make-vector: negative length");
    }
    let fill = args.get(1).cloned().unwrap_or(Value::Nil);
    Value::new_vector(vec![fill; len as usize])
}

fn builtin_vector_p(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("vector?", "exactly 1 argument", args.len());
    }
    Value::Bool(matches!(args[0], Value::Vector(_)))
}

fn builtin_vector_length(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("vector-length", "exactly 1 argument", args.len());
    }
    let items = expect_vector("vector-length", &args[0]);
    Value::Number(items.borrow().len() as i64)
}

fn builtin_vector_ref(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("vector-ref", "exactly 2 arguments", args.len());
    }
    let items = expect_vector("vector-ref", &args[0]);
    let index = expect_index("vector-ref", &args[1]);
    let items = items.borrow();
    if index < 0 || index as usize >= items.len() {
        runtime_error(
            "index",
            format!(
                "vector-ref: index {} out of range for length {}",
                index,
                items.len()
            ),
        );
    }
    items[index as usize].clone()
}

fn builtin_vector_set(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 3 {
        arity_error("vector-set!", "exactly 3 arguments", args.len());
    }
    let items = expect_vector("vector-set!", &args[0]);
    let index = expect_index("vector-set!", &args[1]);
    let value = args[2].clone();
    {
        let mut items = items.borrow_mut();
        if index < 0 || index as usize >= items.len() {
            runtime_error(
                "index",
                format!(
                    "vector-set!: index {} out of range for length {}",
                    index,
                    items.len()
                ),
            );
        }
        items[index as usize] = value.clone();
    }
    crate::vm::gc::shade_value(&value);
    value
}

fn builtin_vector_to_list(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("vector->list", "exactly 1 argument", args.len());
    }
    let items = expect_vector("vector->list", &args[0]);
    let items = items.borrow();
    let mut list = Value::Nil;
    for item in items.iter().rev() {
        list = Value::Cons(Rc::new((item.clone(), list)));
    }
    list
}

fn builtin_list_to_vector(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("list->vector", "exactly 1 argument", args.len());
    }
    let mut current = args[0].clone();
    let mut items = Vec::new();
    while !current.is_nil() {
        match current {
            Value::Cons(pair) => {
                items.push(pair.0.clone());
                current = pair.1.clone();
            }
            other => runtime_error(
                "type",
                format!(
                    "list->vector: expected a proper list, got {} tail",
                    other.type_name()
                ),
            ),
        }
    }
    Value::new_vector(items)
}

fn expect_hash_table<'a>(
    name: &str,
    value: &'a Value,
) -> &'a Rc<RefCell<std::collections::HashMap<HashKey, Value>>> {
    match value {
        Value::HashTable(table) => table,
        other => runtime_error(
            "type",
            format!("{}: expected mitotiga, got {}", name, other.type_name()),
        ),
    }
}

fn expect_hash_key(name: &str, value: &Value) -> HashKey {
    HashKey::from_value(value).unwrap_or_else(|| {
        runtime_error(
            "type",
            format!(
                "{}: expected an atom key, got {}",
                name,
                value.type_name()
            ),
        )
    })
}

fn builtin_make_hash_table(_vm: &mut VM, args: &[Value]) -> Value {
    if !args.is_empty() {
        arity_error("mitotiga", "no arguments", args.len());
    }
    Value::new_hash_table(std::collections::HashMap::new())
}

fn builtin_hash_p(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("mitotigasi", "exactly 1 argument", args.len());
    }
    Value::Bool(matches!(args[0], Value::HashTable(_)))
}

fn builtin_hash_set(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 3 {
        arity_error("mitotigamovo", "exactly 3 arguments", args.len());
    }
    let table = expect_hash_table("mitotigamovo", &args[0]);
    let key = expect_hash_key("mitotigamovo", &args[1]);
    let value = args[2].clone();
    table.borrow_mut().insert(key, value.clone());
    crate::vm::gc::shade_value(&value);
    value
}

fn builtin_hash_ref(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 && args.len() != 3 {
        arity_error("mitotigamito", "2 or 3 arguments", args.len());
    }
    let table = expect_hash_table("mitotigamito", &args[0]);
    let key = expect_hash_key("mitotigamito", &args[1]);
    if let Some(value) = table.borrow().get(&key) {
        return value.clone();
    }
    if args.len() == 3 {
        return args[2].clone();
    }
    runtime_error("key", "mitotigamito: missing key".to_string())
}

fn builtin_hash_has_key(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("mitotigamitosi", "exactly 2 arguments", args.len());
    }
    let table = expect_hash_table("mitotigamitosi", &args[0]);
    let key = expect_hash_key("mitotigamitosi", &args[1]);
    Value::Bool(table.borrow().contains_key(&key))
}

fn builtin_hash_delete(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("mitotigaika", "exactly 2 arguments", args.len());
    }
    let table = expect_hash_table("mitotigaika", &args[0]);
    let key = expect_hash_key("mitotigaika", &args[1]);
    table.borrow_mut().remove(&key);
    Value::Nil
}

fn builtin_hash_count(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("mitotigamani", "exactly 1 argument", args.len());
    }
    let table = expect_hash_table("mitotigamani", &args[0]);
    Value::Number(table.borrow().len() as i64)
}

fn builtin_hash_keys(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("mitotigalawa", "exactly 1 argument", args.len());
    }
    let table = expect_hash_table("mitotigalawa", &args[0]);
    let table = table.borrow();
    let mut list = Value::Nil;
    for key in table.keys() {
        list = Value::Cons(Rc::new((key.to_value(), list)));
    }
    list
}

fn builtin_hash_values(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("mitotigakucha", "exactly 1 argument", args.len());
    }
    let table = expect_hash_table("mitotigakucha", &args[0]);
    let table = table.borrow();
    let mut list = Value::Nil;
    for value in table.values() {
        list = Value::Cons(Rc::new((value.clone(), list)));
    }
    list
}

fn expect_byte(name: &str, value: &Value) -> u8 {
    match value {
        Value::Number(n) if (0..=255).contains(n) => *n as u8,
        Value::Number(n) => runtime_error(
            "range",
            format!("{}: byte value {} is outside 0..255", name, n),
        ),
        other => runtime_error(
            "type",
            format!("{}: expected a byte, got {}", name, other.type_name()),
        ),
    }
}

fn expect_bytes<'a>(name: &str, value: &'a Value) -> &'a Rc<RefCell<Vec<u8>>> {
    match value {
        Value::Bytes(items) => items,
        other => runtime_error(
            "type",
            format!("{}: expected bytes, got {}", name, other.type_name()),
        ),
    }
}

fn builtin_bytes(_vm: &mut VM, args: &[Value]) -> Value {
    let mut items = Vec::with_capacity(args.len());
    for arg in args {
        items.push(expect_byte("bytes", arg));
    }
    Value::Bytes(Rc::new(RefCell::new(items)))
}

fn builtin_make_bytes(_vm: &mut VM, args: &[Value]) -> Value {
    if args.is_empty() || args.len() > 2 {
        arity_error("make-bytes", "1 or 2 arguments", args.len());
    }
    let len = expect_index("make-bytes", &args[0]);
    if len < 0 {
        runtime_error("index", "make-bytes: negative length");
    }
    let fill = match args.get(1) {
        Some(value) => expect_byte("make-bytes", value),
        None => 0,
    };
    Value::Bytes(Rc::new(RefCell::new(vec![fill; len as usize])))
}

fn builtin_bytes_p(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("bytes?", "exactly 1 argument", args.len());
    }
    Value::Bool(matches!(args[0], Value::Bytes(_)))
}

fn builtin_bytes_length(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("bytes-length", "exactly 1 argument", args.len());
    }
    let items = expect_bytes("bytes-length", &args[0]);
    Value::Number(items.borrow().len() as i64)
}

fn builtin_bytes_ref(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("bytes-ref", "exactly 2 arguments", args.len());
    }
    let items = expect_bytes("bytes-ref", &args[0]);
    let index = expect_index("bytes-ref", &args[1]);
    let items = items.borrow();
    if index < 0 || index as usize >= items.len() {
        runtime_error(
            "index",
            format!(
                "bytes-ref: index {} out of range for length {}",
                index,
                items.len()
            ),
        );
    }
    Value::Number(items[index as usize] as i64)
}

fn builtin_bytes_set(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 3 {
        arity_error("bytes-set!", "exactly 3 arguments", args.len());
    }
    let items = expect_bytes("bytes-set!", &args[0]);
    let index = expect_index("bytes-set!", &args[1]);
    let byte = expect_byte("bytes-set!", &args[2]);
    {
        let mut items = items.borrow_mut();
        if index < 0 || index as usize >= items.len() {
            runtime_error(
                "index",
                format!(
                    "bytes-set!: index {} out of range for length {}",
                    index,
                    items.len()
                ),
            );
        }
        items[index as usize] = byte;
    }
    Value::Number(byte as i64)
}

fn builtin_bytes_to_list(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("bytes->list", "exactly 1 argument", args.len());
    }
    let items = expect_bytes("bytes->list", &args[0]);
    let items = items.borrow();
    let mut list = Value::Nil;
    for byte in items.iter().rev() {
        list = Value::Cons(Rc::new((Value::Number(*byte as i64), list)));
    }
    list
}

fn builtin_list_to_bytes(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("list->bytes", "exactly 1 argument", args.len());
    }
    let mut current = args[0].clone();
    let mut items = Vec::new();
    while !current.is_nil() {
        match current {
            Value::Cons(pair) => {
                items.push(expect_byte("list->bytes", &pair.0));
                current = pair.1.clone();
            }
            other => runtime_error(
                "type",
                format!(
                    "list->bytes: expected a proper list, got {} tail",
                    other.type_name()
                ),
            ),
        }
    }
    Value::Bytes(Rc::new(RefCell::new(items)))
}

fn expect_struct<'a>(
    name: &str,
    value: &'a Value,
) -> &'a Rc<RefCell<StructValue>> {
    match value {
        Value::Struct(record) => record,
        other => runtime_error(
            "type",
            format!("{}: expected struct, got {}", name, other.type_name()),
        ),
    }
}

fn builtin_make_struct(_vm: &mut VM, args: &[Value]) -> Value {
    if args.is_empty() {
        arity_error("make-struct", "at least 1 argument", args.len());
    }
    let name = match &args[0] {
        Value::Symbol(name) => name.clone(),
        other => runtime_error(
            "type",
            format!("make-struct: expected symbol name, got {}", other.type_name()),
        ),
    };
    Value::new_struct(name, args[1..].to_vec())
}

fn builtin_struct_p(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("struct?", "exactly 1 argument", args.len());
    }
    Value::Bool(matches!(args[0], Value::Struct(_)))
}

fn builtin_struct_name(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("struct-name", "exactly 1 argument", args.len());
    }
    let record = expect_struct("struct-name", &args[0]);
    Value::Symbol(record.borrow().name.clone())
}

fn builtin_struct_length(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("struct-length", "exactly 1 argument", args.len());
    }
    let record = expect_struct("struct-length", &args[0]);
    Value::Number(record.borrow().fields.len() as i64)
}

fn builtin_struct_ref(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("struct-ref", "exactly 2 arguments", args.len());
    }
    let record = expect_struct("struct-ref", &args[0]);
    let index = expect_index("struct-ref", &args[1]);
    let record = record.borrow();
    if index < 0 || index as usize >= record.fields.len() {
        runtime_error(
            "index",
            format!(
                "struct-ref: index {} out of range for length {}",
                index,
                record.fields.len()
            ),
        );
    }
    record.fields[index as usize].clone()
}

fn builtin_struct_set(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 3 {
        arity_error("struct-set!", "exactly 3 arguments", args.len());
    }
    let record = expect_struct("struct-set!", &args[0]);
    let index = expect_index("struct-set!", &args[1]);
    let value = args[2].clone();
    {
        let mut record = record.borrow_mut();
        if index < 0 || index as usize >= record.fields.len() {
            runtime_error(
                "index",
                format!(
                    "struct-set!: index {} out of range for length {}",
                    index,
                    record.fields.len()
                ),
            );
        }
        record.fields[index as usize] = value.clone();
    }
    crate::vm::gc::shade_value(&value);
    value
}

fn builtin_write_file(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("sys_write_file", "exactly 2 arguments", args.len());
    }
    let path = expect_string("sys_write_file", &args[0]);
    let content = expect_string("sys_write_file", &args[1]);
    match std::fs::write(path, content) {
        Ok(()) => Value::Number(content.len() as i64),
        Err(err) => runtime_error(
            "io",
            format!("sys_write_file: {}: {}", path, err),
        ),
    }
}

fn builtin_append_file(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("sys_append_file", "exactly 2 arguments", args.len());
    }
    let path = expect_string("sys_append_file", &args[0]);
    let content = expect_string("sys_append_file", &args[1]);
    use std::io::Write;
    let result = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| file.write_all(content.as_bytes()));
    match result {
        Ok(()) => Value::Number(content.len() as i64),
        Err(err) => runtime_error(
            "io",
            format!("sys_append_file: {}: {}", path, err),
        ),
    }
}

fn builtin_delete_file(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("sys_delete_file", "exactly 1 argument", args.len());
    }
    let path = expect_string("sys_delete_file", &args[0]);
    match std::fs::remove_file(path) {
        Ok(()) => Value::Bool(true),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Value::Bool(false),
        Err(err) => runtime_error(
            "io",
            format!("sys_delete_file: {}: {}", path, err),
        ),
    }
}

fn builtin_rename_file(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("sys_rename_file", "exactly 2 arguments", args.len());
    }
    let from = expect_string("sys_rename_file", &args[0]);
    let to = expect_string("sys_rename_file", &args[1]);
    match std::fs::rename(from, to) {
        Ok(()) => Value::Bool(true),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Value::Bool(false),
        Err(err) => runtime_error(
            "io",
            format!("sys_rename_file: {} -> {}: {}", from, to, err),
        ),
    }
}

fn builtin_mkdir(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("sys_mkdir", "exactly 1 argument", args.len());
    }
    let path = expect_string("sys_mkdir", &args[0]);
    match std::fs::create_dir_all(path) {
        Ok(()) => Value::Bool(true),
        Err(err) => runtime_error("io", format!("sys_mkdir: {}: {}", path, err)),
    }
}

fn builtin_is_dir(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("sys_is_dir", "exactly 1 argument", args.len());
    }
    let path = expect_string("sys_is_dir", &args[0]);
    Value::Bool(std::path::Path::new(path).is_dir())
}

fn builtin_file_size(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("sys_file_size", "exactly 1 argument", args.len());
    }
    let path = expect_string("sys_file_size", &args[0]);
    match std::fs::metadata(path) {
        Ok(meta) => Value::Number(meta.len() as i64),
        Err(err) => runtime_error(
            "io",
            format!("sys_file_size: {}: {}", path, err),
        ),
    }
}

fn builtin_list_dir(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("sys_list_dir", "exactly 1 argument", args.len());
    }
    let path = expect_string("sys_list_dir", &args[0]);
    let entries = match std::fs::read_dir(path) {
        Ok(entries) => entries,
        Err(err) => runtime_error("io", format!("sys_list_dir: {}: {}", path, err)),
    };
    let mut names = Vec::new();
    for entry in entries {
        match entry {
            Ok(entry) => names.push(entry.file_name().to_string_lossy().into_owned()),
            Err(err) => runtime_error("io", format!("sys_list_dir: {}: {}", path, err)),
        }
    }
    names.sort();
    let mut list = Value::Nil;
    for name in names.into_iter().rev() {
        list = Value::Cons(Rc::new((Value::String(name.into()), list)));
    }
    list
}

fn builtin_getenv(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("sys_getenv", "exactly 1 argument", args.len());
    }
    let name = expect_string("sys_getenv", &args[0]);
    match std::env::var_os(name) {
        Some(value) => Value::String(value.to_string_lossy().into_owned().into()),
        None => Value::Nil,
    }
}

fn builtin_setenv(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("sys_setenv", "exactly 2 arguments", args.len());
    }
    let name = expect_string("sys_setenv", &args[0]);
    let value = expect_string("sys_setenv", &args[1]);
    std::env::set_var(name, value);
    Value::Nil
}

fn builtin_unsetenv(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("sys_unsetenv", "exactly 1 argument", args.len());
    }
    let name = expect_string("sys_unsetenv", &args[0]);
    std::env::remove_var(name);
    Value::Nil
}

fn builtin_stdin_read_line(_vm: &mut VM, args: &[Value]) -> Value {
    if !args.is_empty() {
        arity_error("sys_stdin_read_line", "no arguments", args.len());
    }
    use std::io::BufRead;
    let mut line = String::new();
    match std::io::stdin().lock().read_line(&mut line) {
        Ok(0) => Value::Nil,
        Ok(_) => {
            while line.ends_with('\n') || line.ends_with('\r') {
                line.pop();
            }
            Value::String(line.into())
        }
        Err(err) => runtime_error("io", format!("sys_stdin_read_line: {}", err)),
    }
}

fn builtin_system(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("sys_system", "exactly 1 argument", args.len());
    }
    let command = expect_string("sys_system", &args[0]);
    match std::process::Command::new("sh").arg("-c").arg(command).status() {
        Ok(status) => Value::Number(status.code().unwrap_or(-1) as i64),
        Err(err) => runtime_error(
            "io",
            format!("sys_system: {}: {}", command, err),
        ),
    }
}

fn builtin_sys_connect(vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("sys_connect", "exactly 2 arguments", args.len());
    }
    let host = match &args[0] {
        Value::String(s) | Value::Symbol(s) => s.to_string(),
        other => runtime_error(
            "type",
            format!("sys_connect: expected host string, got {}", other.type_name()),
        ),
    };
    let port = match &args[1] {
        Value::Number(n) if (0..=65535).contains(n) => *n as u16,
        Value::Number(n) => runtime_error(
            "range",
            format!("sys_connect: port {} is outside 0..65535", n),
        ),
        Value::String(s) | Value::Symbol(s) => s.parse::<u16>().unwrap_or_else(|_| {
            runtime_error("range", format!("sys_connect: invalid port '{}'", s))
        }),
        other => runtime_error(
            "type",
            format!("sys_connect: expected port number, got {}", other.type_name()),
        ),
    };
    let stream = std::net::TcpStream::connect((host.as_str(), port)).unwrap_or_else(|err| {
        runtime_error(
            "io",
            format!("sys_connect: failed to connect to {}:{}: {}", host, port, err),
        )
    });
    let fd = vm.alloc_fd();
    vm.sockets.insert(fd, Socket::Stream(stream));
    Value::Number(fd)
}

fn datum_from_expr(expr: &crate::expr::Expr) -> Value {
    datum_from_expr_inner(expr, true)
}

fn datum_from_expr_inner(expr: &crate::expr::Expr, unwrap_quote: bool) -> Value {
    use crate::expr::Expr;
    match expr {
        Expr::Nil => Value::Nil,
        Expr::Atom(tok) => match tok.typ {
            crate::token::TokenType::Number => Value::Number(tok.num),
            crate::token::TokenType::Float => Value::Float(tok.float),
            crate::token::TokenType::Char => Value::Char(tok.ch),
            crate::token::TokenType::String => Value::String(tok.text.clone().into()),
            _ => crate::compiler::Compiler::predefined_value(&tok.text)
                .unwrap_or_else(|| Value::Symbol(tok.text.clone().into())),
        },
        Expr::Cons { lawa, kucha } => {
            if unwrap_quote {
                if let Some(head) = lawa.get_atom() {
                    if head.text == "plata" && !kucha.is_nil() {
                        return datum_from_expr_inner(&kucha.lawa(), false);
                    }
                }
            }
            Value::Cons(Rc::new((
                datum_from_expr_inner(lawa, false),
                datum_from_expr_inner(kucha, false),
            )))
        }
    }
}

fn read_error(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(err) = payload.downcast_ref::<crate::elementary::Error>() {
        err.0.clone()
    } else if let Some(err) = payload.downcast_ref::<&str>() {
        (*err).to_string()
    } else if let Some(err) = payload.downcast_ref::<String>() {
        err.clone()
    } else {
        "invalid input".to_string()
    }
}

fn builtin_read(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("read", "exactly 1 argument", args.len());
    }
    let text = expect_string("read", &args[0]);
    let parsed = catch_unwind(AssertUnwindSafe(|| {
        let mut parser = crate::parser::Parser::new(text);
        loop {
            match parser.skip_space() {
                '\n' => continue,
                '\0' => return None,
                _ => return Some(parser.list()),
            }
        }
    }));
    match parsed {
        Ok(None) => Value::Nil,
        Ok(Some(expr)) => datum_from_expr(&expr),
        Err(payload) => runtime_error("read", read_error(&*payload)),
    }
}

fn expect_port<'a>(name: &str, value: &'a Value) -> &'a Rc<RefCell<OutputPort>> {
    match value {
        Value::Port(port) => port,
        other => runtime_error(
            "type",
            format!("{}: expected output string port, got {}", name, other.type_name()),
        ),
    }
}

fn write_port_text(name: &str, value: &Value, text: &str) -> Value {
    match value {
        Value::Port(port) => {
            let mut port = port.borrow_mut();
            if !port.open {
                runtime_error("port", format!("{}: port is closed", name));
            }
            port.buffer.push_str(text);
            Value::Nil
        }
        Value::FileOutputPort(port) => {
            use std::io::Write;
            let mut port = port.borrow_mut();
            if !port.open {
                runtime_error("port", format!("{}: port is closed", name));
            }
            if let Err(err) = port.file.write_all(text.as_bytes()).and_then(|_| port.file.flush()) {
                runtime_error("io", format!("{}: {}", name, err));
            }
            Value::Nil
        }
        other => runtime_error(
            "type",
            format!("{}: expected output port, got {}", name, other.type_name()),
        ),
    }
}

fn builtin_open_output_string(_vm: &mut VM, args: &[Value]) -> Value {
    if !args.is_empty() {
        arity_error("open-output-string", "no arguments", args.len());
    }
    Value::Port(Rc::new(RefCell::new(OutputPort {
        buffer: String::new(),
        open: true,
    })))
}

fn builtin_open_input_string(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("open-input-string", "exactly 1 argument", args.len());
    }
    let text = expect_string("open-input-string", &args[0]);
    Value::InputPort(Rc::new(RefCell::new(InputPort {
        text: text.to_string(),
        pos: 0,
        open: true,
        name: None,
    })))
}

fn builtin_open_input_file(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("open-input-file", "exactly 1 argument", args.len());
    }
    let path = expect_string("open-input-file", &args[0]);
    match std::fs::read_to_string(path) {
        Ok(text) => Value::InputPort(Rc::new(RefCell::new(InputPort {
            text,
            pos: 0,
            open: true,
            name: Some(path.to_string()),
        }))),
        Err(err) => runtime_error("io", format!("open-input-file: {}: {}", path, err)),
    }
}

fn builtin_open_output_file(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("open-output-file", "exactly 1 argument", args.len());
    }
    let path = expect_string("open-output-file", &args[0]);
    match std::fs::File::create(path) {
        Ok(file) => Value::FileOutputPort(Rc::new(RefCell::new(FileOutputPort {
            file,
            path: path.to_string(),
            open: true,
        }))),
        Err(err) => runtime_error("io", format!("open-output-file: {}: {}", path, err)),
    }
}

fn builtin_port_p(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("port?", "exactly 1 argument", args.len());
    }
    Value::Bool(matches!(
        args[0],
        Value::Port(_) | Value::InputPort(_) | Value::FileOutputPort(_)
    ))
}

fn builtin_write_to(_vm: &mut VM, args: &[Value]) -> Value {
    if args.is_empty() {
        arity_error("write-to", "at least 1 argument", args.len());
    }
    let mut text = String::new();
    for (i, value) in args[1..].iter().enumerate() {
        if i > 0 {
            text.push(' ');
        }
        text.push_str(&value.to_string());
    }
    write_port_text("write-to", &args[0], &text)
}

fn builtin_display_to(_vm: &mut VM, args: &[Value]) -> Value {
    if args.is_empty() {
        arity_error("display-to", "at least 1 argument", args.len());
    }
    let mut text = String::new();
    for (i, value) in args[1..].iter().enumerate() {
        if i > 0 {
            text.push(' ');
        }
        text.push_str(&value.display_string());
    }
    write_port_text("display-to", &args[0], &text)
}

fn builtin_write_string(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("write-string", "exactly 2 arguments", args.len());
    }
    let text = expect_string("write-string", &args[1]);
    write_port_text("write-string", &args[0], text)
}

fn builtin_read_line(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("read-line", "exactly 1 argument", args.len());
    }
    match &args[0] {
        Value::InputPort(port) => {
            let mut port = port.borrow_mut();
            if !port.open {
                runtime_error("port", "read-line: port is closed");
            }
            if port.pos >= port.text.len() {
                return Value::Nil;
            }
            let rest = &port.text[port.pos..];
            let (line, advance) = match rest.find('\n') {
                Some(index) => (&rest[..index], index + 1),
                None => (rest, rest.len()),
            };
            let line = line.strip_suffix('\r').unwrap_or(line).to_string();
            port.pos += advance;
            Value::String(line.into())
        }
        other => runtime_error(
            "type",
            format!("read-line: expected input port, got {}", other.type_name()),
        ),
    }
}

fn builtin_read_char(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("read-char", "exactly 1 argument", args.len());
    }
    match &args[0] {
        Value::InputPort(port) => {
            let mut port = port.borrow_mut();
            if !port.open {
                runtime_error("port", "read-char: port is closed");
            }
            let Some(ch) = port.text[port.pos..].chars().next() else {
                return Value::Nil;
            };
            port.pos += ch.len_utf8();
            Value::Char(ch)
        }
        other => runtime_error(
            "type",
            format!("read-char: expected input port, got {}", other.type_name()),
        ),
    }
}

fn builtin_get_output_string(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("get-output-string", "exactly 1 argument", args.len());
    }
    let port = expect_port("get-output-string", &args[0]);
    Value::String(port.borrow().buffer.clone().into())
}

fn builtin_close_port(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("close-port", "exactly 1 argument", args.len());
    }
    match &args[0] {
        Value::Port(port) => port.borrow_mut().open = false,
        Value::InputPort(port) => port.borrow_mut().open = false,
        Value::FileOutputPort(port) => port.borrow_mut().open = false,
        other => runtime_error(
            "type",
            format!("close-port: expected port, got {}", other.type_name()),
        ),
    }
    Value::Nil
}

fn builtin_function_doc(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("function-doc", "exactly 1 argument", args.len());
    }
    match &args[0] {
        Value::Closure(closure) => match &closure.func.doc {
            Some(doc) => Value::String(doc.clone().into()),
            None => Value::Nil,
        },
        other => runtime_error(
            "type",
            format!("function-doc: expected closure, got {}", other.type_name()),
        ),
    }
}

fn error_parts<'a>(value: &'a Value) -> Option<(&'a Value, &'a Value)> {
    let Value::Cons(head) = value else {
        return None;
    };
    match &head.0 {
        Value::Symbol(sym) if &**sym == "error" => {}
        _ => return None,
    }
    let Value::Cons(kind_cell) = &head.1 else {
        return None;
    };
    let Value::Cons(message_cell) = &kind_cell.1 else {
        return None;
    };
    if !message_cell.1.is_nil() {
        return None;
    }
    Some((&kind_cell.0, &message_cell.0))
}

fn builtin_error_p(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("error?", "exactly 1 argument", args.len());
    }
    Value::Bool(error_parts(&args[0]).is_some())
}

fn builtin_error_kind(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("error-kind", "exactly 1 argument", args.len());
    }
    match error_parts(&args[0]) {
        Some((kind, _)) => kind.clone(),
        None => runtime_error("type", "error-kind: expected error value"),
    }
}

fn builtin_error_message(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("error-message", "exactly 1 argument", args.len());
    }
    match error_parts(&args[0]) {
        Some((_, message)) => message.clone(),
        None => runtime_error("type", "error-message: expected error value"),
    }
}

fn builtin_function_p(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("function?", "exactly 1 argument", args.len());
    }
    Value::Bool(matches!(args[0], Value::Closure(_) | Value::Builtin(_)))
}

fn builtin_function_name(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("function-name", "exactly 1 argument", args.len());
    }
    match &args[0] {
        Value::Closure(closure) => Value::Symbol(closure.func.name.clone().into()),
        Value::Builtin(_) => Value::Nil,
        other => runtime_error(
            "type",
            format!("function-name: expected function, got {}", other.type_name()),
        ),
    }
}

fn builtin_function_arity(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("function-arity", "exactly 1 argument", args.len());
    }
    match &args[0] {
        Value::Closure(closure) => Value::Number(closure.func.num_params as i64),
        Value::Builtin(_) => Value::Nil,
        other => runtime_error(
            "type",
            format!("function-arity: expected function, got {}", other.type_name()),
        ),
    }
}

fn builtin_apply(vm: &mut VM, args: &[Value]) -> Value {
    if args.len() < 2 {
        arity_error("apply", "at least 2 arguments", args.len());
    }
    let func = args[0].clone();
    let mut call_args = args[1..args.len() - 1].to_vec();
    let mut current = args[args.len() - 1].clone();
    while !current.is_nil() {
        match current {
            Value::Cons(pair) => {
                call_args.push(pair.0.clone());
                current = pair.1.clone();
            }
            other => runtime_error(
                "type",
                format!(
                    "apply: expected a proper argument list, got {} tail",
                    other.type_name()
                ),
            ),
        }
    }
    vm.call_value(func, call_args)
}

fn token_atom(typ: TokenType, text: String, num: i64, float: f64, ch: char) -> Rc<Expr> {
    Rc::new(Expr::Atom(Rc::new(Token {
        typ,
        text,
        num,
        float,
        ch,
        line: 0,
        col: 0,
    })))
}

fn expr_from_value(value: &Value) -> Rc<Expr> {
    match value {
        Value::Nil => Rc::new(Expr::Nil),
        Value::Number(n) => token_atom(TokenType::Number, String::new(), *n, 0.0, '\0'),
        Value::Float(f) => token_atom(TokenType::Float, String::new(), 0, *f, '\0'),
        Value::Char(c) => token_atom(TokenType::Char, String::new(), 0, 0.0, *c),
        Value::String(s) => token_atom(TokenType::String, s.to_string(), 0, 0.0, '\0'),
        Value::Bool(true) => Rc::new(Expr::Atom(Rc::new(make_tiga("da")))),
        Value::Bool(false) => Rc::new(Expr::Atom(Rc::new(make_tiga("nye")))),
        Value::Symbol(s) => Rc::new(Expr::Atom(Rc::new(make_tiga(s)))),
        Value::Cons(pair) => upa(expr_from_value(&pair.0), expr_from_value(&pair.1)),
        other => runtime_error(
            "type",
            format!("eval: unsupported datum {}", other.type_name()),
        ),
    }
}

fn builtin_eval(vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("eval", "exactly 1 argument", args.len());
    }
    let expr = expr_from_value(&args[0]);
    let (func, globals) = Compiler::compile_toplevel(&[expr]);
    for (name, value) in globals {
        vm.define_global(&name, value);
    }
    let closure = Value::Closure(Rc::new(Closure {
        func: Rc::new(func),
        upvalues: Vec::new(),
    }));
    vm.call_value(closure, Vec::new())
}

fn builtin_values(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() == 1 {
        return args[0].clone();
    }
    Value::Values(Rc::new(args.to_vec()))
}

fn builtin_call_with_values(vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("call-with-values", "exactly 2 arguments", args.len());
    }
    let produced = vm.call_value(args[0].clone(), Vec::new());
    let call_args = match produced {
        Value::Values(values) => values.as_ref().clone(),
        value => vec![value],
    };
    vm.call_value(args[1].clone(), call_args)
}

fn values_list(values: &[Value]) -> Value {
    let mut list = Value::Nil;
    for value in values.iter().rev() {
        list = Value::Cons(Rc::new((value.clone(), list)));
    }
    list
}

fn builtin_values_to_list(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("values->list", "exactly 1 argument", args.len());
    }
    match &args[0] {
        Value::Values(values) => values_list(values),
        value => values_list(std::slice::from_ref(value)),
    }
}

fn builtin_list_to_values(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("list->values", "exactly 1 argument", args.len());
    }
    let mut values = Vec::new();
    let mut current = args[0].clone();
    while let Value::Cons(pair) = current {
        values.push(pair.0.clone());
        current = pair.1.clone();
    }
    if !current.is_nil() {
        runtime_error("type", "list->values: expected a proper list");
    }
    Value::Values(Rc::new(values))
}

fn builtin_values_p(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("values?", "exactly 1 argument", args.len());
    }
    Value::Bool(matches!(args[0], Value::Values(_)))
}

fn builtin_unix_time(_vm: &mut VM, args: &[Value]) -> Value {
    if !args.is_empty() {
        arity_error("sys_unix_time", "no arguments", args.len());
    }
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    Value::Number(seconds as i64)
}

fn builtin_unix_time_ms(_vm: &mut VM, args: &[Value]) -> Value {
    if !args.is_empty() {
        arity_error("sys_unix_time_ms", "no arguments", args.len());
    }
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    Value::Number(millis as i64)
}

fn builtin_sleep_ms(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("sys_sleep_ms", "exactly 1 argument", args.len());
    }
    let millis = expect_index("sys_sleep_ms", &args[0]);
    if millis < 0 {
        runtime_error("range", "sys_sleep_ms: negative duration");
    }
    std::thread::sleep(std::time::Duration::from_millis(millis as u64));
    Value::Nil
}

fn builtin_utc_time(_vm: &mut VM, args: &[Value]) -> Value {
    if !args.is_empty() {
        arity_error("sys_utc_time", "no arguments", args.len());
    }
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let (year, month, day, hour, minute, second) = utc_parts(seconds);
    Value::new_vector(vec![
        Value::Number(year),
        Value::Number(month as i64),
        Value::Number(day as i64),
        Value::Number(hour as i64),
        Value::Number(minute as i64),
        Value::Number(second as i64),
    ])
}

struct JsonParser<'a> {
    chars: Vec<char>,
    pos: usize,
    text: &'a str,
}

impl<'a> JsonParser<'a> {
    fn new(text: &'a str) -> Self {
        JsonParser {
            chars: text.chars().collect(),
            pos: 0,
            text,
        }
    }

    fn error(&self, message: &str) -> ! {
        runtime_error(
            "json",
            format!("json-parse: {} at position {}", message, self.pos),
        )
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn next(&mut self) -> Option<char> {
        let ch = self.peek();
        if ch.is_some() {
            self.pos += 1;
        }
        ch
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
            self.pos += 1;
        }
    }

    fn expect(&mut self, expected: char) {
        if self.next() != Some(expected) {
            self.error(&format!("expected '{}'", expected));
        }
    }

    fn parse(&mut self) -> Value {
        self.skip_ws();
        let value = self.parse_value(0);
        self.skip_ws();
        if self.peek().is_some() {
            self.error("trailing data");
        }
        value
    }

    fn parse_value(&mut self, depth: usize) -> Value {
        if depth > 256 {
            self.error("nesting too deep");
        }
        self.skip_ws();
        match self.peek() {
            Some('{') => self.parse_object(depth + 1),
            Some('[') => self.parse_array(depth + 1),
            Some('"') => Value::String(self.parse_string().into()),
            Some('t') => {
                self.parse_literal("true");
                Value::Bool(true)
            }
            Some('f') => {
                self.parse_literal("false");
                Value::Bool(false)
            }
            Some('n') => {
                self.parse_literal("null");
                Value::Nil
            }
            Some('-' | '0'..='9') => self.parse_number(),
            Some(other) => self.error(&format!("unexpected character '{}'", other)),
            None => self.error("unexpected end of input"),
        }
    }

    fn parse_literal(&mut self, text: &str) {
        for expected in text.chars() {
            if self.next() != Some(expected) {
                self.error(&format!("expected '{}'", text));
            }
        }
    }

    fn parse_string(&mut self) -> String {
        self.expect('"');
        let mut out = String::new();
        loop {
            match self.next() {
                Some('"') => return out,
                Some('\\') => match self.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('/') => out.push('/'),
                    Some('b') => out.push('\u{0008}'),
                    Some('f') => out.push('\u{000C}'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('u') => {
                        let mut code = self.parse_hex4();
                        if (0xD800..=0xDBFF).contains(&code) {
                            if self.next() != Some('\\') || self.next() != Some('u') {
                                self.error("invalid surrogate pair");
                            }
                            let low = self.parse_hex4();
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                self.error("invalid surrogate pair");
                            }
                            code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                        }
                        match char::from_u32(code) {
                            Some(ch) => out.push(ch),
                            None => self.error("invalid unicode escape"),
                        }
                    }
                    _ => self.error("invalid escape"),
                },
                Some(ch) if ch < '\u{0020}' => self.error("control character in string"),
                Some(ch) => out.push(ch),
                None => self.error("unterminated string"),
            }
        }
    }

    fn parse_hex4(&mut self) -> u32 {
        let mut code = 0u32;
        for _ in 0..4 {
            let ch = self.next().unwrap_or('\0');
            let digit = ch.to_digit(16).unwrap_or_else(|| self.error("invalid hex digit"));
            code = (code << 4) | digit;
        }
        code
    }

    fn parse_number(&mut self) -> Value {
        let start = self.pos;
        while matches!(self.peek(), Some('-' | '+' | '.' | 'e' | 'E' | '0'..='9')) {
            self.pos += 1;
        }
        let raw: String = self.chars[start..self.pos].iter().collect();
        let is_float = raw.contains('.') || raw.contains('e') || raw.contains('E');
        if !is_float {
            if let Ok(n) = raw.parse::<i64>() {
                return Value::Number(n);
            }
        }
        match raw.parse::<f64>() {
            Ok(n) if n.is_finite() => Value::Float(n),
            _ => self.error("invalid number"),
        }
    }

    fn parse_array(&mut self, depth: usize) -> Value {
        self.expect('[');
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(']') {
            self.pos += 1;
            return Value::new_vector(items);
        }
        loop {
            items.push(self.parse_value(depth));
            self.skip_ws();
            match self.next() {
                Some(',') => continue,
                Some(']') => break,
                _ => self.error("expected ',' or ']'"),
            }
        }
        Value::new_vector(items)
    }

    fn parse_object(&mut self, depth: usize) -> Value {
        self.expect('{');
        self.skip_ws();
        let mut map = std::collections::HashMap::new();
        if self.peek() == Some('}') {
            self.pos += 1;
            return Value::new_hash_table(map);
        }
        loop {
            self.skip_ws();
            if self.peek() != Some('"') {
                self.error("object key must be a string");
            }
            let key = self.parse_string();
            self.skip_ws();
            self.expect(':');
            let value = self.parse_value(depth);
            map.insert(HashKey::String(key.into()), value);
            self.skip_ws();
            match self.next() {
                Some(',') => continue,
                Some('}') => break,
                _ => self.error("expected ',' or '}'"),
            }
        }
        let _ = self.text;
        Value::new_hash_table(map)
    }
}

fn builtin_json_parse(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("json-parse", "exactly 1 argument", args.len());
    }
    let text = expect_string("json-parse", &args[0]);
    JsonParser::new(text).parse()
}

fn json_escape(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch < '\u{0020}' => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out
}

fn json_stringify_value(value: &Value, depth: usize) -> String {
    if depth > 256 {
        runtime_error("json", "json-stringify: nesting too deep");
    }
    match value {
        Value::Nil => "null".to_string(),
        Value::Bool(true) => "true".to_string(),
        Value::Bool(false) => "false".to_string(),
        Value::Number(n) => n.to_string(),
        Value::Float(f) => {
            if !f.is_finite() {
                runtime_error("json", "json-stringify: non-finite float");
            }
            format!("{:?}", f)
        }
        Value::String(s) | Value::Symbol(s) => format!("\"{}\"", json_escape(s)),
        Value::Char(c) => format!("\"{}\"", json_escape(&c.to_string())),
        Value::Cons(_) => {
            let mut items = Vec::new();
            let mut current = value.clone();
            while !current.is_nil() {
                match current {
                    Value::Cons(pair) => {
                        items.push(json_stringify_value(&pair.0, depth + 1));
                        current = pair.1.clone();
                    }
                    other => runtime_error(
                        "json",
                        format!(
                            "json-stringify: expected a proper list, got {} tail",
                            other.type_name()
                        ),
                    ),
                }
            }
            format!("[{}]", items.join(","))
        }
        Value::Vector(items) => {
            let items = items.borrow();
            let rendered: Vec<String> = items
                .iter()
                .map(|item| json_stringify_value(item, depth + 1))
                .collect();
            format!("[{}]", rendered.join(","))
        }
        Value::HashTable(table) => {
            let table = table.borrow();
            let mut fields = Vec::new();
            for (key, value) in table.iter() {
                let key = match key {
                    HashKey::String(s) | HashKey::Symbol(s) => s.to_string(),
                    _ => runtime_error(
                        "json",
                        "json-stringify: object keys must be strings or symbols",
                    ),
                };
                fields.push(format!(
                    "\"{}\":{}",
                    json_escape(&key),
                    json_stringify_value(value, depth + 1)
                ));
            }
            format!("{{{}}}", fields.join(","))
        }
        other => runtime_error(
            "json",
            format!("json-stringify: unsupported value {}", other.type_name()),
        ),
    }
}

fn builtin_json_stringify(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("json-stringify", "exactly 1 argument", args.len());
    }
    Value::String(json_stringify_value(&args[0], 0).into())
}

#[cfg(unix)]
struct PosixRegex {
    re: libc::regex_t,
}

#[cfg(unix)]
impl Drop for PosixRegex {
    fn drop(&mut self) {
        unsafe { libc::regfree(&mut self.re) };
    }
}

#[cfg(unix)]
fn compile_regex(pattern: &str) -> PosixRegex {
    let c_pattern = CString::new(pattern)
        .unwrap_or_else(|_| runtime_error("regex", "pattern contains NUL"));
    let mut re: libc::regex_t = unsafe { std::mem::zeroed() };
    let code = unsafe { libc::regcomp(&mut re, c_pattern.as_ptr(), 1) };
    if code != 0 {
        let mut message = vec![0u8; 256];
        unsafe {
            libc::regerror(code, &re, message.as_mut_ptr() as *mut libc::c_char, message.len());
        }
        let end = message.iter().position(|byte| *byte == 0).unwrap_or(message.len());
        let text = String::from_utf8_lossy(&message[..end]).into_owned();
        runtime_error("regex", text);
    }
    PosixRegex { re }
}

#[cfg(unix)]
fn regex_exec(regex: &PosixRegex, text: &str, offset: usize) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    if offset > bytes.len() {
        return None;
    }
    let c_text = CString::new(&bytes[offset..])
        .unwrap_or_else(|_| runtime_error("regex", "text contains NUL"));
    let mut matched: libc::regmatch_t = unsafe { std::mem::zeroed() };
    let code = unsafe {
        libc::regexec(
            &regex.re,
            c_text.as_ptr(),
            1,
            &mut matched,
            0,
        )
    };
    if code != 0 || matched.rm_so < 0 || matched.rm_eo < matched.rm_so {
        return None;
    }
    Some((
        offset + matched.rm_so as usize,
        offset + matched.rm_eo as usize,
    ))
}

#[cfg(unix)]
fn builtin_regex_match(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("regex-match?", "exactly 2 arguments", args.len());
    }
    let pattern = expect_string("regex-match?", &args[0]);
    let text = expect_string("regex-match?", &args[1]);
    let regex = compile_regex(pattern);
    Value::Bool(regex_exec(&regex, text, 0).is_some())
}

#[cfg(unix)]
fn builtin_regex_find(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("regex-find", "exactly 2 arguments", args.len());
    }
    let pattern = expect_string("regex-find", &args[0]);
    let text = expect_string("regex-find", &args[1]);
    let regex = compile_regex(pattern);
    match regex_exec(&regex, text, 0) {
        Some((start, end)) => Value::String(
            String::from_utf8_lossy(&text.as_bytes()[start..end])
                .into_owned()
                .into(),
        ),
        None => Value::Nil,
    }
}

#[cfg(unix)]
fn regex_capture_count(pattern: &str) -> usize {
    let mut count = 0;
    let mut escaped = false;
    let mut in_class = false;
    for ch in pattern.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '[' => in_class = true,
            ']' => in_class = false,
            '(' if !in_class => count += 1,
            _ => {}
        }
    }
    count
}

#[cfg(unix)]
fn builtin_regex_captures(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("regex-captures", "exactly 2 arguments", args.len());
    }
    let pattern = expect_string("regex-captures", &args[0]);
    let text = expect_string("regex-captures", &args[1]);
    let regex = compile_regex(pattern);
    let c_text = CString::new(text)
        .unwrap_or_else(|_| runtime_error("regex", "text contains NUL"));
    let count = (regex_capture_count(pattern) + 1).min(10);
    let mut matches = vec![unsafe { std::mem::zeroed::<libc::regmatch_t>() }; count];
    let code = unsafe {
        libc::regexec(
            &regex.re,
            c_text.as_ptr(),
            count,
            matches.as_mut_ptr(),
            0,
        )
    };
    if code != 0 {
        return Value::Nil;
    }
    let bytes = text.as_bytes();
    let mut captured = Vec::with_capacity(count);
    for matched in matches {
        if matched.rm_so < 0 || matched.rm_eo < matched.rm_so {
            captured.push(Value::Nil);
        } else {
            let start = matched.rm_so as usize;
            let end = matched.rm_eo as usize;
            captured.push(Value::String(
                String::from_utf8_lossy(&bytes[start..end]).into_owned().into(),
            ));
        }
    }
    Value::new_vector(captured)
}

#[cfg(unix)]
fn builtin_regex_replace(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 3 {
        arity_error("regex-replace", "exactly 3 arguments", args.len());
    }
    let pattern = expect_string("regex-replace", &args[0]);
    let text = expect_string("regex-replace", &args[1]);
    let replacement = expect_string("regex-replace", &args[2]);
    let regex = compile_regex(pattern);
    let bytes = text.as_bytes();
    let mut out = String::new();
    let mut copied = 0usize;
    let mut search = 0usize;
    loop {
        let Some((start, end)) = regex_exec(&regex, text, search) else {
            break;
        };
        out.push_str(&String::from_utf8_lossy(&bytes[copied..start]));
        out.push_str(replacement);
        copied = end;
        if end == start {
            if let Some(ch) = text[end..].chars().next() {
                out.push_str(&String::from_utf8_lossy(&bytes[end..end + ch.len_utf8()]));
                copied = end + ch.len_utf8();
                search = copied;
            } else {
                break;
            }
        } else {
            search = end;
        }
    }
    out.push_str(&String::from_utf8_lossy(&bytes[copied..]));
    Value::String(out.into())
}

#[cfg(unix)]
fn builtin_regex_split(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("regex-split", "exactly 2 arguments", args.len());
    }
    let pattern = expect_string("regex-split", &args[0]);
    let text = expect_string("regex-split", &args[1]);
    let regex = compile_regex(pattern);
    let bytes = text.as_bytes();
    let mut pieces = Vec::new();
    let mut copied = 0usize;
    let mut search = 0usize;
    loop {
        let Some((start, end)) = regex_exec(&regex, text, search) else {
            break;
        };
        pieces.push(String::from_utf8_lossy(&bytes[copied..start]).into_owned());
        copied = end;
        if end == start {
            if let Some(ch) = text[end..].chars().next() {
                search = end + ch.len_utf8();
            } else {
                break;
            }
        } else {
            search = end;
        }
    }
    pieces.push(String::from_utf8_lossy(&bytes[copied..]).into_owned());
    Value::new_vector(
        pieces.into_iter().map(|piece| Value::String(piece.into())).collect(),
    )
}

fn builtin_gc(vm: &mut VM, args: &[Value]) -> Value {
    if !args.is_empty() {
        arity_error("pupu", "no arguments", args.len());
    }
    Value::Number(vm.gc() as i64)
}

fn builtin_gc_count(vm: &mut VM, args: &[Value]) -> Value {
    if !args.is_empty() {
        arity_error("pupumani", "no arguments", args.len());
    }
    Value::Number(vm.gc_count() as i64)
}

fn builtin_gc_start(vm: &mut VM, args: &[Value]) -> Value {
    if !args.is_empty() {
        arity_error("pupumovo", "no arguments", args.len());
    }
    Value::Number(vm.gc_start() as i64)
}

fn builtin_gc_step(vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("pupueleka", "exactly 1 argument", args.len());
    }
    let limit = expect_index("pupueleka", &args[0]);
    if limit < 0 {
        runtime_error("range", "pupueleka: negative step");
    }
    Value::Number(vm.gc_step(limit as usize) as i64)
}

fn builtin_gc_finish(vm: &mut VM, args: &[Value]) -> Value {
    if !args.is_empty() {
        arity_error("pupusada", "no arguments", args.len());
    }
    Value::Number(vm.gc_finish() as i64)
}

fn builtin_gc_parallel(vm: &mut VM, args: &[Value]) -> Value {
    if args.len() > 1 {
        arity_error("pupukuzi", "0 or 1 arguments", args.len());
    }
    let threads = match args.first() {
        Some(value) => expect_index("pupukuzi", value).max(1) as usize,
        None => std::thread::available_parallelism()
            .map(|count| count.get())
            .unwrap_or(1),
    };
    Value::Number(vm.gc_parallel(threads) as i64)
}

fn builtin_gc_background(vm: &mut VM, args: &[Value]) -> Value {
    if !args.is_empty() {
        arity_error("pupudomu", "no arguments", args.len());
    }
    Value::Number(vm.gc_background_start() as i64)
}

fn builtin_kw_ref(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("kw-ref", "exactly 2 arguments", args.len());
    }
    let mut current = args[0].clone();
    while !current.is_nil() {
        let pair = match current {
            Value::Cons(pair) => pair,
            other => runtime_error(
                "keyword-args",
                format!("kw-ref: expected a keyword list, got {} tail", other.type_name()),
            ),
        };
        let value_pair = match &pair.1 {
            Value::Cons(value) => value,
            _ => runtime_error("keyword-args", "kw-ref: odd keyword argument list"),
        };
        if values_eq(&pair.0, &args[1]) {
            return value_pair.0.clone();
        }
        current = value_pair.1.clone();
    }
    Value::Nil
}

fn expect_char(name: &str, value: &Value) -> char {
    match value {
        Value::Char(ch) => *ch,
        other => runtime_error(
            "type",
            format!("{}: expected char, got {}", name, other.type_name()),
        ),
    }
}

fn builtin_string_upcase(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("string-upcase", "exactly 1 argument", args.len());
    }
    Value::String(expect_string("string-upcase", &args[0]).to_uppercase().into())
}

fn builtin_string_downcase(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("string-downcase", "exactly 1 argument", args.len());
    }
    Value::String(expect_string("string-downcase", &args[0]).to_lowercase().into())
}

fn builtin_string_to_list(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("string->list", "exactly 1 argument", args.len());
    }
    let text = expect_string("string->list", &args[0]);
    let mut list = Value::Nil;
    for ch in text.chars().rev() {
        list = Value::Cons(Rc::new((Value::Char(ch), list)));
    }
    list
}

fn builtin_list_to_string(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("list->string", "exactly 1 argument", args.len());
    }
    let mut out = String::new();
    let mut current = args[0].clone();
    while !current.is_nil() {
        match current {
            Value::Cons(pair) => {
                match &pair.0 {
                    Value::Char(ch) => out.push(*ch),
                    Value::String(text) | Value::Symbol(text) => out.push_str(text),
                    other => runtime_error(
                        "type",
                        format!("list->string: expected char, got {}", other.type_name()),
                    ),
                }
                current = pair.1.clone();
            }
            other => runtime_error(
                "type",
                format!("list->string: expected proper list, got {}", other.type_name()),
            ),
        }
    }
    Value::String(out.into())
}

fn builtin_string_append(_vm: &mut VM, args: &[Value]) -> Value {
    let mut out = String::new();
    for arg in args {
        match arg {
            Value::String(text) | Value::Symbol(text) => out.push_str(text),
            other => runtime_error(
                "type",
                format!("string-append: expected string, got {}", other.type_name()),
            ),
        }
    }
    Value::String(out.into())
}

fn builtin_char_p(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(matches!(args[0], Value::Char(_)))
}

fn builtin_char_to_integer(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("char->integer", "exactly 1 argument", args.len());
    }
    Value::Number(expect_char("char->integer", &args[0]) as u32 as i64)
}

fn builtin_integer_to_char(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("integer->char", "exactly 1 argument", args.len());
    }
    let code = args[0].as_number();
    if code < 0 {
        runtime_error("range", "integer->char: negative code point");
    }
    match char::from_u32(code as u32) {
        Some(ch) => Value::Char(ch),
        None => runtime_error("range", "integer->char: invalid code point"),
    }
}

fn builtin_char_alphabetic(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(expect_char("char-alphabetic?", &args[0]).is_alphabetic())
}

fn builtin_char_numeric(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(expect_char("char-numeric?", &args[0]).is_numeric())
}

fn builtin_char_whitespace(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(expect_char("char-whitespace?", &args[0]).is_whitespace())
}

fn builtin_char_upper_case(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(expect_char("char-upper-case?", &args[0]).is_uppercase())
}

fn builtin_char_lower_case(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(expect_char("char-lower-case?", &args[0]).is_lowercase())
}

fn builtin_char_upcase(_vm: &mut VM, args: &[Value]) -> Value {
    let ch = expect_char("char-upcase", &args[0]);
    Value::Char(ch.to_uppercase().next().unwrap_or(ch))
}

fn builtin_char_downcase(_vm: &mut VM, args: &[Value]) -> Value {
    let ch = expect_char("char-downcase", &args[0]);
    Value::Char(ch.to_lowercase().next().unwrap_or(ch))
}

fn builtin_vector_map(vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("vector-map", "exactly 2 arguments", args.len());
    }
    let func = args[0].clone();
    let items = match &args[1] {
        Value::Vector(items) => items.borrow().clone(),
        other => runtime_error(
            "type",
            format!("vector-map: expected vector, got {}", other.type_name()),
        ),
    };
    let mapped = items
        .into_iter()
        .map(|item| vm.call_value(func.clone(), vec![item]))
        .collect();
    Value::new_vector(mapped)
}

fn builtin_vector_for_each(vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("vector-for-each", "exactly 2 arguments", args.len());
    }
    let func = args[0].clone();
    let items = match &args[1] {
        Value::Vector(items) => items.borrow().clone(),
        other => runtime_error(
            "type",
            format!("vector-for-each: expected vector, got {}", other.type_name()),
        ),
    };
    for item in items {
        vm.call_value(func.clone(), vec![item]);
    }
    Value::Nil
}

fn builtin_vector_copy(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 && args.len() != 3 {
        arity_error("vector-copy", "1 or 3 arguments", args.len());
    }
    let items = match &args[0] {
        Value::Vector(items) => items.borrow().clone(),
        other => runtime_error(
            "type",
            format!("vector-copy: expected vector, got {}", other.type_name()),
        ),
    };
    let (start, end) = if args.len() == 3 {
        (expect_index("vector-copy", &args[1]), expect_index("vector-copy", &args[2]))
    } else {
        (0, items.len() as i64)
    };
    if start < 0 || end < start || end > items.len() as i64 {
        runtime_error("index", "vector-copy: range out of bounds");
    }
    Value::new_vector(items[start as usize..end as usize].to_vec())
}

fn builtin_vector_fill(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("vector-fill!", "exactly 2 arguments", args.len());
    }
    match &args[0] {
        Value::Vector(items) => {
            for item in items.borrow_mut().iter_mut() {
                *item = args[1].clone();
            }
            args[0].clone()
        }
        other => runtime_error(
            "type",
            format!("vector-fill!: expected vector, got {}", other.type_name()),
        ),
    }
}

fn builtin_vector_append(_vm: &mut VM, _args: &[Value]) -> Value {
    let mut out = Vec::new();
    for arg in _args {
        match arg {
            Value::Vector(items) => out.extend(items.borrow().iter().cloned()),
            other => runtime_error(
                "type",
                format!("vector-append: expected vector, got {}", other.type_name()),
            ),
        }
    }
    Value::new_vector(out)
}

#[cfg(unix)]
fn builtin_sys_spawn(vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("sys_spawn", "exactly 1 argument", args.len());
    }
    let task = args[0].clone();
    let pid = unsafe { libc::fork() };
    if pid < 0 {
        runtime_error("io", "sys_spawn: fork failed");
    }
    if pid == 0 {
        let code = match vm.call_value(task, Vec::new()) {
            Value::Number(value) => value,
            Value::Nil => 0,
            Value::Bool(value) => {
                if value { 0 } else { 1 }
            }
            _ => 0,
        };
        unsafe { libc::_exit((code & 0xff) as libc::c_int) }
    }
    Value::Number(pid as i64)
}

#[cfg(unix)]
fn builtin_sys_waitpid(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("sys_waitpid", "exactly 1 argument", args.len());
    }
    let pid = args[0].as_number() as libc::pid_t;
    let mut status: libc::c_int = 0;
    let result = unsafe { libc::waitpid(pid, &mut status, 0) };
    if result < 0 {
        return Value::Number(-1);
    }
    if libc::WIFEXITED(status) {
        Value::Number(libc::WEXITSTATUS(status) as i64)
    } else if libc::WIFSIGNALED(status) {
        Value::Number(128 + libc::WTERMSIG(status) as i64)
    } else {
        Value::Number(-1)
    }
}

fn builtin_bigint(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 1 {
        arity_error("bigint", "exactly 1 argument", args.len());
    }
    match &args[0] {
        Value::BigInt(value) => Value::BigInt(value.clone()),
        Value::Number(value) => Value::BigInt(Rc::new(BigInt::from_i64(*value))),
        Value::String(text) | Value::Symbol(text) => match BigInt::parse(text) {
            Ok(value) => Value::BigInt(Rc::new(value)),
            Err(err) => runtime_error("type", err),
        },
        other => runtime_error(
            "type",
            format!("bigint: expected string or integer, got {}", other.type_name()),
        ),
    }
}

fn builtin_bignum_p(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(matches!(args[0], Value::BigInt(_)))
}

fn builtin_complex(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("complex", "exactly 2 arguments", args.len());
    }
    Value::Complex(args[0].as_f64(), args[1].as_f64())
}

fn builtin_complex_p(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(matches!(args[0], Value::Complex(_, _)))
}

fn builtin_real_part(_vm: &mut VM, args: &[Value]) -> Value {
    match &args[0] {
        Value::Complex(re, _) => Value::Float(*re),
        other => Value::Float(other.as_f64()),
    }
}

fn builtin_imag_part(_vm: &mut VM, args: &[Value]) -> Value {
    match &args[0] {
        Value::Complex(_, im) => Value::Float(*im),
        _ => Value::Float(0.0),
    }
}

fn builtin_conjugate(_vm: &mut VM, args: &[Value]) -> Value {
    match &args[0] {
        Value::Complex(re, im) => Value::Complex(*re, -*im),
        other => Value::Complex(other.as_f64(), 0.0),
    }
}

fn builtin_ratio(_vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("ratio", "exactly 2 arguments", args.len());
    }
    make_rational(args[0].as_number(), args[1].as_number())
}

fn builtin_rational_p(_vm: &mut VM, args: &[Value]) -> Value {
    Value::Bool(matches!(args[0], Value::Rational(_, _)))
}

fn builtin_numerator(_vm: &mut VM, args: &[Value]) -> Value {
    match &args[0] {
        Value::Rational(n, _) => Value::Number(*n),
        other => runtime_error(
            "type",
            format!("numerator: expected rational, got {}", other.type_name()),
        ),
    }
}

fn builtin_denominator(_vm: &mut VM, args: &[Value]) -> Value {
    match &args[0] {
        Value::Rational(_, d) => Value::Number(*d),
        other => runtime_error(
            "type",
            format!("denominator: expected rational, got {}", other.type_name()),
        ),
    }
}

fn builtin_sys_set_nonblocking(vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("sys_set_nonblocking", "exactly 2 arguments", args.len());
    }
    let fd = args[0].as_number();
    let enabled = args[1].is_truthy();
    let socket = vm
        .sockets
        .get(&fd)
        .unwrap_or_else(|| runtime_error("io", format!("sys_set_nonblocking: invalid fd {}", fd)));
    let result = match socket {
        Socket::Listener(listener) => listener.set_nonblocking(enabled),
        Socket::Stream(stream) => stream.set_nonblocking(enabled),
        Socket::TlsListener(listener) => listener.listener.set_nonblocking(enabled),
        Socket::TlsStream(stream) => stream.stream.set_nonblocking(enabled),
    };
    match result {
        Ok(()) => Value::Bool(true),
        Err(e) => runtime_error(
            "io",
            format!("sys_set_nonblocking: failed for fd {}: {}", fd, e),
        ),
    }
}

#[cfg(unix)]
fn builtin_sys_wait_readable(vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("sys_wait_readable", "exactly 2 arguments", args.len());
    }
    let fd = args[0].as_number();
    let timeout = match &args[1] {
        Value::Number(n) if *n >= 0 => *n as libc::c_int,
        Value::Number(_) => runtime_error("io", "sys_wait_readable: timeout must be non-negative"),
        _ => runtime_error(
            "io",
            format!("sys_wait_readable: expected timeout number, got {:?}", args[1]),
        ),
    };
    let raw = {
        let socket = vm.sockets.get(&fd).unwrap_or_else(|| {
            runtime_error("io", format!("sys_wait_readable: invalid fd {}", fd))
        });
        match socket {
            Socket::Listener(listener) => {
                use std::os::unix::io::AsRawFd;
                listener.as_raw_fd()
            }
            Socket::Stream(stream) => {
                use std::os::unix::io::AsRawFd;
                stream.as_raw_fd()
            }
            Socket::TlsListener(listener) => {
                use std::os::unix::io::AsRawFd;
                listener.listener.as_raw_fd()
            }
            Socket::TlsStream(stream) => {
                use std::os::unix::io::AsRawFd;
                stream.stream.as_raw_fd()
            }
        }
    };
    let mut poll_fd = libc::pollfd {
        fd: raw,
        events: libc::POLLIN,
        revents: 0,
    };
    let result = unsafe { libc::poll(&mut poll_fd, 1, timeout) };
    if result < 0 {
        let err = std::io::Error::last_os_error();
        if err.kind() == std::io::ErrorKind::Interrupted {
            return Value::Bool(false);
        }
        runtime_error("io", format!("sys_wait_readable: poll failed: {}", err));
    }
    Value::Bool(result > 0 && (poll_fd.revents & libc::POLLIN) != 0)
}

#[cfg(unix)]
fn builtin_sys_read_http_timeout(vm: &mut VM, args: &[Value]) -> Value {
    if args.len() != 2 {
        arity_error("sys_read_http_timeout", "exactly 2 arguments", args.len());
    }
    let fd = args[0].as_number();
    let timeout = match &args[1] {
        Value::Number(n) if *n >= 0 => *n as i64,
        Value::Number(_) => {
            runtime_error("io", "sys_read_http_timeout: timeout must be non-negative")
        }
        _ => runtime_error(
            "io",
            format!(
                "sys_read_http_timeout: expected timeout number, got {:?}",
                args[1]
            ),
        ),
    };
    let socket = vm.sockets.remove(&fd).unwrap_or_else(|| {
        runtime_error("io", format!("sys_read_http_timeout: invalid fd {}", fd))
    });
    match socket {
        Socket::Stream(mut stream) => {
            use std::io::Read;
            use std::os::unix::io::AsRawFd;
            use std::time::{Duration, Instant};
            let deadline = Instant::now() + Duration::from_millis(timeout as u64);
            let mut buffer = Vec::new();
            let mut temp = [0u8; 4096];
            let mut complete = false;
            loop {
                let now = Instant::now();
                if now >= deadline {
                    break;
                }
                let remaining = (deadline - now).as_millis().min(i32::MAX as u128) as libc::c_int;
                let mut poll_fd = libc::pollfd {
                    fd: stream.as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                };
                let ready = unsafe { libc::poll(&mut poll_fd, 1, remaining) };
                if ready < 0 {
                    let err = std::io::Error::last_os_error();
                    if err.kind() == std::io::ErrorKind::Interrupted {
                        continue;
                    }
                    runtime_error(
                        "io",
                        format!("sys_read_http_timeout: poll failed: {}", err),
                    );
                }
                if ready == 0 {
                    break;
                }
                match stream.read(&mut temp) {
                    Ok(0) => {
                        complete = !buffer.is_empty();
                        break;
                    }
                    Ok(n) => {
                        buffer.extend_from_slice(&temp[..n]);
                        if let Some(head_end) = buffer.windows(4).position(|w| w == b"\r\n\r\n")
                        {
                            let header_end = head_end + 4;
                            let headers = String::from_utf8_lossy(&buffer[..head_end]);
                            let content_length = headers
                                .lines()
                                .find_map(|line| {
                                    let lower = line.to_ascii_lowercase();
                                    lower
                                        .strip_prefix("content-length:")
                                        .and_then(|value| value.trim().parse::<usize>().ok())
                                })
                                .unwrap_or(0);
                            if buffer.len() >= header_end + content_length {
                                complete = true;
                                break;
                            }
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                    Err(e) => {
                        vm.sockets.insert(fd, Socket::Stream(stream));
                        runtime_error(
                            "io",
                            format!("sys_read_http_timeout: read failed: {}", e),
                        );
                    }
                }
            }
            vm.sockets.insert(fd, Socket::Stream(stream));
            if complete {
                Value::String(String::from_utf8_lossy(&buffer).into_owned().into())
            } else {
                Value::Nil
            }
        }
        _ => runtime_error(
            "io",
            format!("sys_read_http_timeout: fd {} is not a stream", fd),
        ),
    }
}
