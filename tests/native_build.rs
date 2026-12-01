use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use mita::backend::build::{build_files, BuildOptions};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn tool_exists(name: &str) -> bool {
    if Command::new(name)
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return true;
    }
    if let Ok(entries) = std::fs::read_dir("/usr/lib") {
        for entry in entries.flatten() {
            let dir = entry.path();
            let dirname = dir
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            if dirname.starts_with("llvm-") && dir.join("bin").join(name).exists() {
                return true;
            }
        }
    }
    false
}

fn tempdir() -> PathBuf {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "mita-native-{}-{}-{}",
        std::process::id(),
        n,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn tools_available() -> bool {
    tool_exists("mlir-translate") && tool_exists("llc")
}

/// Builds and runs a single source program, returning its stdout.
fn run_program(source: &str) -> String {
    let dir = tempdir();
    let src = dir.join("prog.mita");
    std::fs::write(&src, source).unwrap();
    let exe = dir.join("prog");
    build_files(
        &[src.display().to_string()],
        &BuildOptions {
            target: "x86_64-unknown-linux-gnu".into(),
            output: exe.clone(),
            emit_mlir: None,
            emit_object: false,
            keep_temps: false,
        },
    )
    .unwrap();
    let out = Command::new(&exe).output().unwrap();
    assert!(
        out.status.success(),
        "program failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn builds_and_runs_add_program() {
    if !tools_available() {
        return;
    }
    let dir = tempdir();
    let src = dir.join("add.mita");
    std::fs::write(&src, "(beru (celi 1 2))").unwrap();
    let exe = dir.join("add");
    build_files(
        &[src.display().to_string()],
        &BuildOptions {
            target: "x86_64-unknown-linux-gnu".into(),
            output: exe.clone(),
            emit_mlir: None,
            emit_object: false,
            keep_temps: false,
        },
    )
    .unwrap();
    let out = Command::new(&exe).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "3\nnil\n");
}

#[test]
fn build_does_not_require_cc_env() {
    if !tools_available() {
        return;
    }
    let dir = tempdir();
    let src = dir.join("no-cc.mita");
    std::fs::write(&src, "(celi 20 22)").unwrap();
    let exe = dir.join("no-cc");
    let out = Command::new(env!("CARGO_BIN_EXE_mita"))
        .env("CC", "/definitely/not/a/compiler")
        .args([
            "sada",
            src.to_str().unwrap(),
            "-o",
            exe.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "mita sada should not need CC:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&exe).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout), "42\n");
}

#[test]
fn builds_all_special_forms() {
    if !tools_available() {
        return;
    }
    let cases = [
        (
            "(zido ((f (muhe (x) (celi x 1)))) (f 5))",
            "6\n",
        ),
        ("(zido ((f (muhe () 42))) (f))", "42\n"),
        (
            "(sada ((inc (muhe (x) (celi x 1))))) (inc 5)",
            "6\n",
        ),
        (
            "(sada (\
               (myeven (muhe (n) (ka (shato n 0) da (myodd (lata n 1))))) \
               (myodd (muhe (n) (ka (shato n 0) nye (myeven (lata n 1))))))) \
             (myeven 10)",
            "da\n",
        ),
        ("(zido ((x 1) (y 2)) (celi x y))", "3\n"),
        ("(zido () 1)", "1\n"),
        ("(zido ((x 1)) (zido ((x 2)) x))", "2\n"),
        ("(ka da 'yes 'no)", "yes\n"),
        ("(ka nye 'yes 'no)", "no\n"),
        ("(ka 42 'yes 'no)", "no\n"),
        ("(dala ((shato 1 2) 'a) (da 'b))", "b\n"),
        ("(dala ((shato 1 2) 'a) 'fallback)", "fallback\n"),
        ("(dala ((shato 1 2) 'a) (celi 1 2))", "3\n"),
        ("(in 1 2 3)", "3\n"),
        ("(in)", "nil\n"),
        (
            "(zido ((x 1) (y 2)) (in (movo x 3 y 4) (celi x y)))",
            "7\n",
        ),
        ("'a", "a\n"),
        ("'(1 2)", "(1 2)\n"),
    ];

    for (source, expected) in cases {
        assert_eq!(run_program(source), expected, "source: {}", source);
    }
}

#[test]
fn runs_expressions_control_flow_and_locals() {
    if !tools_available() {
        return;
    }
    let cases = [
        ("(ka (shato 1 1) 10 20)", "10\n"),
        ("(zido ((x 1)) (movo x (celi x 1)) x)", "2\n"),
        ("(in 1 2 3)", "3\n"),
        ("(dala ((shato 1 2) 10) 20)", "20\n"),
        ("(dala ((shato 1 2) 10) (celi 1 2))", "3\n"),
        ("(dala ((shato 1 1) 10) 20)", "10\n"),
        ("(lawa (upa 1 2))", "1\n"),
        ("'(1 2)", "(1 2)\n"),
        ("(beru \"hi\")", "\"hi\"\nnil\n"),
    ];
    for (source, expected) in cases {
        let out = run_program(source);
        assert_eq!(out, expected, "source: {}", source);
    }
}

/// Builds and runs a program read from an example file, returning its stdout.
fn run_example(name: &str) -> String {
    if !tools_available() {
        return String::new();
    }
    let dir = tempdir();
    let src = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join(name);
    let exe = dir.join("prog");
    build_files(
        &[src.display().to_string()],
        &BuildOptions {
            target: "x86_64-unknown-linux-gnu".into(),
            output: exe.clone(),
            emit_mlir: None,
            emit_object: false,
            keep_temps: false,
        },
    )
    .unwrap();
    let out = Command::new(&exe).output().unwrap();
    assert!(
        out.status.success(),
        "program failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

/// Builds and runs a program assembled from multiple source files.
fn run_files(files: &[(&str, &str)]) -> String {
    let dir = tempdir();
    let mut inputs = Vec::new();
    for (name, source) in files {
        let path = dir.join(name);
        std::fs::write(&path, source).unwrap();
        inputs.push(path.display().to_string());
    }
    let exe = dir.join("prog");
    build_files(
        &inputs,
        &BuildOptions {
            target: "x86_64-unknown-linux-gnu".into(),
            output: exe.clone(),
            emit_mlir: None,
            emit_object: false,
            keep_temps: false,
        },
    )
    .unwrap();
    let out = Command::new(&exe).output().unwrap();
    assert!(
        out.status.success(),
        "program failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn builds_and_runs_factorial() {
    if !tools_available() {
        return;
    }
    let out = run_example("factorial.mita");
    assert_eq!(out, "120\n");
}

#[test]
fn builds_and_runs_fibonacci() {
    if !tools_available() {
        return;
    }
    let out = run_example("fibonacci.mita");
    assert_eq!(out, "5\n");
}

#[test]
fn builds_and_runs_cond() {
    if !tools_available() {
        return;
    }
    let out = run_example("cond.mita");
    assert_eq!(out, "no\n");
}

#[test]
fn builds_and_runs_setq() {
    if !tools_available() {
        return;
    }
    let out = run_example("setq.mita");
    assert_eq!(out, "(2 . 1)\n");
}

/// A `dala` whose last clause has a falsy test and an uncallable head reaches
/// the `mita_panic` fallback at runtime. Regression for the NUL-termination
/// bug: the panic message must be a proper C string.
#[test]
fn cond_implicit_else_panics_on_uncallable_head() {
    if !tools_available() {
        return;
    }
    let dir = tempdir();
    let src = dir.join("prog.mita");
    std::fs::write(&src, "(dala (nye 1))").unwrap();
    let exe = dir.join("prog");
    build_files(
        &[src.display().to_string()],
        &BuildOptions {
            target: "x86_64-unknown-linux-gnu".into(),
            output: exe.clone(),
            emit_mlir: None,
            emit_object: false,
            keep_temps: false,
        },
    )
    .unwrap();
    let out = Command::new(&exe).output().unwrap();
    assert!(
        !out.status.success(),
        "expected panic (non-zero exit), but the program succeeded"
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("cond: implicit else clause is not callable"),
        "stderr did not contain the panic message: {}",
        stderr
    );
}

#[test]
fn runs_higher_order_lambda() {
    if !tools_available() {
        return;
    }
    let out = run_program("((muhe (f) (f 5)) (muhe (x) (celi x x)))");
    assert_eq!(out, "10\n");
}

#[test]
fn runs_mutual_recursion() {
    if !tools_available() {
        return;
    }
    let out = run_program(
        "(sada (\
         (myeven (muhe (n) (ka (shato n 0) da (myodd (lata n 1))))) \
         (myodd (muhe (n) (ka (shato n 0) nye (myeven (lata n 1))))))) \
         (myeven 10)",
    );
    assert_eq!(out, "da\n");
}

#[test]
fn builds_from_multiple_files() {
    if !tools_available() {
        return;
    }
    let out = run_files(&[
        ("lib.mita", "(sada ((double (muhe (x) (kuzi x du)))))"),
        ("app.mita", "(double 21)"),
    ]);
    assert_eq!(out, "42\n");
}

#[test]
fn local_lambda_shadows_muhe() {
    if !tools_available() {
        return;
    }
    let out = run_program(
        "(sada ((f (muhe (x) (celi x 1))))) \
         (zido ((f (muhe (x) (celi x 2)))) (f 5))",
    );
    assert_eq!(out, "7\n");
}

#[test]
fn local_lambda_shadows_builtin() {
    if !tools_available() {
        return;
    }
    let out = run_program("(zido ((celi (muhe (x) (kuzi x x)))) (celi 5))");
    assert_eq!(out, "25\n");
}

/// Cross builds are opt-in: only run when `MITA_TEST_CROSS=1` (requires target
/// sysroot libc/libgcc and qemu-user on the host).
fn cross_enabled() -> bool {
    std::env::var("MITA_TEST_CROSS").as_deref() == Ok("1")
}

/// Builds `source` for `target` and runs the result under qemu with `-L sysroot`.
fn run_cross(source: &str, target: &str, qemu: &str, sysroot: &str) -> String {
    let dir = tempdir();
    let src = dir.join("prog.mita");
    std::fs::write(&src, source).unwrap();
    let exe = dir.join("prog");
    build_files(
        &[src.display().to_string()],
        &BuildOptions {
            target: target.into(),
            output: exe.clone(),
            emit_mlir: None,
            emit_object: false,
            keep_temps: false,
        },
    )
    .unwrap();
    let out = Command::new(qemu)
        .arg("-L")
        .arg(sysroot)
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "cross program failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn builds_aarch64_and_runs_under_qemu() {
    if !cross_enabled() {
        return;
    }
    let out = run_cross(
        "(celi 20 22)",
        "aarch64-unknown-linux-gnu",
        "qemu-aarch64",
        "/usr/aarch64-linux-gnu",
    );
    assert_eq!(out, "42\n");
}

#[test]
fn builds_riscv64_and_runs_under_qemu() {
    if !cross_enabled() {
        return;
    }
    let out = run_cross(
        "(celi 20 22)",
        "riscv64-unknown-linux-gnu",
        "qemu-riscv64",
        "/usr/riscv64-linux-gnu",
    );
    assert_eq!(out, "42\n");
}

#[test]
fn builds_and_runs_type_hints() {
    if !tools_available() {
        return;
    }
    let out = run_program(
        "(in (sama ((mani n) (upa xs))) (sama mani (celi 1 2)))",
    );
    assert_eq!(out, "3\n");
}

#[test]
fn builds_and_runs_type_hint_tail_call() {
    if !tools_available() {
        return;
    }
    let out = run_program(
        "(sada ((f (muhe (n) (sama mani (ka (shato n unu) n (f (lata n unu)))))))) (f 5000)",
    );
    assert_eq!(out, "1\n");
}

#[test]
fn native_runs_capturing_lambdas() {
    if !tools_available() {
        return;
    }
    assert_eq!(
        run_program("(sada ((make (muhe (n) (muhe () n))))) ((make 7))"),
        "7\n"
    );
    assert_eq!(
        run_program(
            "(sada ((make (muhe (n) (zido ((k (celi n 1))) (muhe () k)))))) ((make 7))"
        ),
        "8\n"
    );
    assert_eq!(
        run_program("(sada ((make (muhe (n) (muhe () (muhe () n)))))) (((make 5)))"),
        "5\n"
    );
}

#[test]
fn native_captured_cells_are_shared_and_mutable() {
    if !tools_available() {
        return;
    }
    let source = "(sada ((make (muhe (n) (upa (muhe () n) (muhe (x) (movo n x)))))))
      (zido ((p (make 1)))
        (in
          ((kucha p) 9)
          ((lawa p))))";
    assert_eq!(run_program(source), "9\n");
}

#[test]
fn native_ffi_calls_shared_library() {
    if !tools_available() {
        return;
    }
    let lib = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/libmita_test.so");
    if !std::path::Path::new(lib).exists() {
        return;
    }
    let source = format!(
        "(beru (mite \"{lib}\" \"mita_test_forty_two\"))\n\
         (beru (mite \"{lib}\" \"mita_test_negate\" 5))\n\
         (beru (mite \"{lib}\" \"mita_test_add\" 3 4))\n\
         (beru (mite \"{lib}\" \"mita_test_strlen\" \"hello\"))\n\
         (beru (mite_str \"{lib}\" \"mita_test_greet\" \"mita\"))\n\
         (beru (mite_str \"{lib}\" \"mita_test_repeat\" \"ab\" 3))"
    );
    assert_eq!(
        run_program(&source),
        "42\n-5\n7\n5\n\"hello mita\"\n\"ababab\"\nnil\n"
    );
}

#[test]
fn native_string_builtins() {
    if !tools_available() {
        return;
    }
    let source = "(beru (string_length \"héllo\"))
      (beru (substring \"hello\" 1 3))
      (beru (substring \"hello\" 2))
      (beru (string=? \"a\" \"a\" \"a\"))
      (beru (string=? \"a\" \"b\"))
      (beru (string->symbol \"foo\"))
      (beru (symbol->string 'foo))
      (beru (number->string 42))
      (display \"hi \" 3)
      (write \"x\")
      (beru \"\")";
    assert_eq!(
        run_program(source),
        "5\n\"el\"\n\"llo\"\nda\nnye\nfoo\n\"foo\"\n\"42\"\nhi  3\"x\"\"\"\nnil\n"
    );
}

#[test]
fn native_tcp_server_accepts_and_replies() {
    if !tools_available() {
        return;
    }
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::{Duration, Instant};

    let probe = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = probe.local_addr().unwrap().port();
    drop(probe);

    let dir = tempdir();
    let src = dir.join("server.mita");
    std::fs::write(
        &src,
        format!(
            "(zido ((fd (sys_listen {port} \"127.0.0.1\")))
               (zido ((client (sys_accept fd)))
                 (in
                   (beru (sys_read client))
                   (beru (sys_peer_addr client))
                   (sys_write client \"native-pong\")
                   (sys_close client)
                   (sys_close fd))))"
        ),
    )
    .unwrap();
    let exe = dir.join("server");
    build_files(
        &[src.display().to_string()],
        &BuildOptions {
            target: "x86_64-unknown-linux-gnu".into(),
            output: exe.clone(),
            emit_mlir: None,
            emit_object: false,
            keep_temps: false,
        },
    )
    .unwrap();
    let child = Command::new(&exe)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut stream = loop {
        match TcpStream::connect(("127.0.0.1", port)) {
            Ok(stream) => break stream,
            Err(_) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(err) => panic!("native server did not start: {}", err),
        }
    };
    stream.write_all(b"native-ping").unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert_eq!(response, "native-pong");
    drop(stream);

    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("native-ping"), "stdout: {stdout}");
    assert!(stdout.contains("127.0.0.1"), "stdout: {stdout}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn native_expands_macros() {
    if !tools_available() {
        return;
    }
    let source = "(samasada square (x) (platashato (kuzi ,x ,x)))
      (samasada make-answer (name value)
        (platashato (sada ((,name (muhe () ,value))))))
      (make-answer answer 42)
      (sada ((f (muhe (x) (square x)))))
      (beru (answer))
      (f 3)";
    assert_eq!(run_program(source), "42\n9\n");
}

#[test]
fn native_http_helpers_serve_a_request() {
    if !tools_available() {
        return;
    }
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::{Duration, Instant};

    let probe = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = probe.local_addr().unwrap().port();
    drop(probe);

    let dir = tempdir();
    let src = dir.join("http.mita");
    let source = format!(
        "(sada
          ((serve (muhe (fd)
            (zido ((client (sys_accept fd)))
              (in
                (zido ((raw (sys_read_http client)))
                  (dala ((nyasi raw) nye)
                    (da
                      (zido ((req (sys_http_parse_request raw)))
                        (sys_write client
                          (sys_http_response 200
                            (sys_string_concat \"hello \" (lawa (kucha req)))
                            \"text/plain\"))))))
                (sys_close client)
                (serve fd)))))))
        (zido ((fd (sys_listen {port} \"127.0.0.1\")))
          (serve fd))"
    );
    std::fs::write(&src, source).unwrap();
    let exe = dir.join("http");
    build_files(
        &[src.display().to_string()],
        &BuildOptions {
            target: "x86_64-unknown-linux-gnu".into(),
            output: exe.clone(),
            emit_mlir: None,
            emit_object: false,
            keep_temps: false,
        },
    )
    .unwrap();
    let mut child = Command::new(&exe)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut stream = loop {
        match TcpStream::connect(("127.0.0.1", port)) {
            Ok(stream) => break stream,
            Err(_) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(err) => panic!("native http server did not start: {}", err),
        }
    };
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    stream
        .write_all(b"GET /hello?x=1 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 200"), "{}", response);
    assert!(response.contains("Content-Type: text/plain"), "{}", response);
    assert!(response.ends_with("hello /hello"), "{}", response);
    let _ = child.kill();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn native_conditions_raise_catch_and_cleanup() {
    if !tools_available() {
        return;
    }
    let source = "(beru (platasi (muhe (e) 'caught) 42))
      (beru (platasi (muhe (e) e) (upano 'boom)))
      (beru (platasi (muhe (e) (lawa (kucha e))) (gusha 1 0)))
      (zido ((n 0))
        (in
          (platasi (muhe (e) 0)
            (plataunta (upano 'x) (movo n 1)))
          (beru n)))
      (zido ((n 0))
        (in
          (plataunta (movo n 2) (movo n 3))
          (beru n)))";
    assert_eq!(
        run_program(source),
        "42\nboom\nruntime\n1\n3\nnil\n"
    );
}

#[test]
fn native_conservative_gc_keeps_live_values_and_collects_garbage() {
    if !tools_available() {
        return;
    }
    let source = "(beru (pupumani))
      (zido ((keep (upa 1 2)))
        (in
          (beru (pupu))
          (beru keep)
          (beru (pupumani))))
      (zido ((i 0))
        (in
          (domusi (aba i 1000)
            (in (upa i i) (movo i (celi i 1))))
          (beru (aba 0 (pupu)))
          (beru (pupumani))))";
    let output = run_program(source);
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines[0], "0", "{output}");
    assert_eq!(lines[1], "0", "{output}");
    assert_eq!(lines[2], "(1 . 2)", "{output}");
    assert_eq!(lines[3], "2", "{output}");
    assert_eq!(lines[4], "da", "{output}");
    assert!(
        lines[5].parse::<u64>().map(|n| n > 0).unwrap_or(false),
        "{output}"
    );
    assert_eq!(lines[6], "nil", "{output}");
}

#[test]
fn native_gc_keeps_captured_closures_alive() {
    if !tools_available() {
        return;
    }
    let source = "(sada ((make (muhe (n) (upa (muhe () n) (muhe (x) (movo n x)))))))
      (zido ((p (make 1)))
        (in
          (beru (pupu))
          ((kucha p) 9)
          (beru ((lawa p)))))";
    let output = run_program(source);
    let lines: Vec<&str> = output.lines().collect();
    assert!(lines[0].parse::<u64>().is_ok(), "{output}");
    assert_eq!(lines[1], "9", "{output}");
    assert_eq!(lines[2], "nil", "{output}");
}

#[test]
fn native_http_examples_serve_requests() {
    if !tools_available() {
        return;
    }
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::{Duration, Instant};

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let http = root.join("odomu/http.mita");

    fn free_port() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    }

    fn wait_request(port: u16, path: &str) -> String {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut stream = loop {
            match TcpStream::connect(("127.0.0.1", port)) {
                Ok(stream) => break stream,
                Err(_) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(err) => panic!("native server did not start: {}", err),
            }
        };
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        write!(
            stream,
            "GET {} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
            path
        )
        .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }

    for (example, args, needle) in [
        ("web_server.mita", Vec::<String>::new(), "Mosi mita!"),
        (
            "fileserver.mita",
            vec!["examples/public".to_string()],
            "MITA File Server",
        ),
    ] {
        let port = free_port();
        let src = root.join("examples").join(example);
        let dir = tempdir();
        let exe = dir.join("server");
        build_files(
            &[
                http.display().to_string(),
                root.join("odomu/http_tls.mita").display().to_string(),
                src.display().to_string(),
            ],
            &BuildOptions {
                target: "x86_64-unknown-linux-gnu".into(),
                output: exe.clone(),
                emit_mlir: None,
                emit_object: false,
                keep_temps: false,
            },
        )
        .unwrap();
        let mut command = Command::new(&exe);
        command.current_dir(&root);
        command.arg(port.to_string());
        for arg in args {
            command.arg(arg);
        }
        let mut child = command
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        for _ in 0..3 {
            if let Ok(stream) = TcpStream::connect(("127.0.0.1", port)) {
                drop(stream);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let response = wait_request(port, "/");
        assert!(
            response.starts_with("HTTP/1.1 200"),
            "{}: {}",
            example,
            response
        );
        assert!(response.contains(needle), "{}: {}", example, response);
        let _ = child.kill();
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn native_https_example_accepts_tls_requests() {
    if !tools_available() {
        return;
    }
    if Command::new("openssl").arg("--version").output().is_err()
        || Command::new("curl").arg("--version").output().is_err()
    {
        return;
    }
    use std::net::{TcpListener, TcpStream};
    use std::time::{Duration, Instant};

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = tempdir();
    let cert = dir.join("cert.pem");
    let key = dir.join("key.pem");
    assert!(
        Command::new("openssl")
            .args([
                "req",
                "-x509",
                "-newkey",
                "rsa:2048",
                "-nodes",
                "-keyout",
                key.to_str().unwrap(),
                "-out",
                cert.to_str().unwrap(),
                "-days",
                "1",
                "-subj",
                "/CN=localhost",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success()
    );
    let probe = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = probe.local_addr().unwrap().port();
    drop(probe);
    let exe = dir.join("https_server");
    build_files(
        &[
            root.join("odomu/http.mita").display().to_string(),
            root.join("odomu/http_tls.mita").display().to_string(),
            root.join("examples/https_server.mita")
                .display()
                .to_string(),
        ],
        &BuildOptions {
            target: "x86_64-unknown-linux-gnu".into(),
            output: exe.clone(),
            emit_mlir: None,
            emit_object: false,
            keep_temps: false,
        },
    )
    .unwrap();
    let mut child = Command::new(&exe)
        .arg(port.to_string())
        .arg(cert.to_str().unwrap())
        .arg(key.to_str().unwrap())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(Instant::now() < deadline, "native https server did not start");
        std::thread::sleep(Duration::from_millis(20));
    }
    let out = Command::new("curl")
        .args([
            "-k",
            "-sS",
            "-o",
            "-",
            "-w",
            "\n%{http_code}",
            &format!("https://127.0.0.1:{}/native", port),
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "curl failed");
    let body = String::from_utf8_lossy(&out.stdout);
    assert!(body.contains("hello https /native"), "body: {body}");
    assert!(body.trim_end().ends_with("200"), "body: {body}");
    let _ = child.kill();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn native_https_fileserver_serves_static_files() {
    if !tools_available() {
        return;
    }
    if Command::new("openssl").arg("--version").output().is_err()
        || Command::new("curl").arg("--version").output().is_err()
    {
        return;
    }
    use std::net::{TcpListener, TcpStream};
    use std::time::{Duration, Instant};

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = tempdir();
    let cert = dir.join("cert.pem");
    let key = dir.join("key.pem");
    assert!(
        Command::new("openssl")
            .args([
                "req", "-x509", "-newkey", "rsa:2048", "-nodes",
                "-keyout", key.to_str().unwrap(),
                "-out", cert.to_str().unwrap(),
                "-days", "1", "-subj", "/CN=localhost",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success()
    );
    let probe = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = probe.local_addr().unwrap().port();
    drop(probe);
    let exe = dir.join("fileserver");
    build_files(
        &[
            root.join("odomu/http.mita").display().to_string(),
            root.join("odomu/http_tls.mita").display().to_string(),
            root.join("examples/fileserver.mita").display().to_string(),
        ],
        &BuildOptions {
            target: "x86_64-unknown-linux-gnu".into(),
            output: exe.clone(),
            emit_mlir: None,
            emit_object: false,
            keep_temps: false,
        },
    )
    .unwrap();
    let mut child = Command::new(&exe)
        .current_dir(&root)
        .arg(port.to_string())
        .arg("examples/public")
        .arg(cert.to_str().unwrap())
        .arg(key.to_str().unwrap())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(Instant::now() < deadline, "https fileserver did not start");
        std::thread::sleep(Duration::from_millis(20));
    }
    let out = Command::new("curl")
        .args([
            "-k",
            "-sS",
            &format!("https://127.0.0.1:{}/", port),
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let body = String::from_utf8_lossy(&out.stdout);
    assert!(body.contains("MITA File Server"), "body: {body}");
    let _ = child.kill();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn native_float_literals_and_arithmetic() {
    if !tools_available() {
        return;
    }
    let out = run_program(
        "(beru 1.5)
         (beru (celi 1 2.5))
         (beru (shato 1 1.0))
         (beru (gusha 5.0 2))",
    );
    assert_eq!(out, "1.5\n3.5\nda\n2.5\nnil\n");
}

#[test]
fn native_char_literals_print() {
    if !tools_available() {
        return;
    }
    let out = run_program(
        "(beru #\\a)
         (beru #\\space)
         (beru #\\x41)",
    );
    assert_eq!(out, "#\\a\n#\\space\n#\\A\nnil\n");
}

#[test]
fn native_vectors() {
    if !tools_available() {
        return;
    }
    let out = run_program(
        "(zido ((v (vector 1 2 3)))
           (in
             (vector-set! v 1 9)
             (beru (vector-length v))
             (beru (vector-ref v 1))
             (beru v)
             (beru (vector->list v))
             (beru (list->vector '(4 5)))
             (beru (make-vector 2 0))))",
    );
    assert_eq!(
        out,
        "3\n9\n#(1 9 3)\n(1 9 3)\n#(4 5)\n#(0 0)\nnil\n"
    );
}

#[test]
fn native_bytevectors() {
    if !tools_available() {
        return;
    }
    let out = run_program(
        "(zido ((b (bytes 1 2 3)))
           (in
             (bytes-set! b 1 9)
             (beru (bytes-length b))
             (beru (bytes-ref b 1))
             (beru b)
             (beru (bytes->list b))
             (beru (list->bytes '(4 5)))
             (beru (make-bytes 2 0))
             (beru (bytes? b))
             (beru (bytes? 1))))",
    );
    assert_eq!(
        out,
        "3\n9\n#u8(1 9 3)\n(1 9 3)\n#u8(4 5)\n#u8(0 0)\nda\nnye\nnil\n"
    );
}

#[test]
fn native_hash_tables() {
    if !tools_available() {
        return;
    }
    let out = run_program(
        "(zido ((h (mitotiga)))
           (in
             (mitotigamovo h 'a 1)
             (mitotigamovo h 'b 2)
             (beru (mitotigamito h 'a))
             (beru (mitotigamito h 'missing 9))
             (beru (mitotigamitosi h 'b))
             (mitotigaika h 'b)
             (beru (mitotigamani h))
             (beru (mitotigasi h))
             (beru (mitotigasi 1))))",
    );
    assert_eq!(out, "1\n9\nda\n1\nda\nnye\nnil\n");
}

#[test]
fn native_structs() {
    if !tools_available() {
        return;
    }
    let out = run_program(
        "(zido ((s (make-struct 'point 3 4)))
           (in
             (beru (struct? s))
             (beru (struct-name s))
             (beru (struct-length s))
             (beru (struct-ref s 0))
             (struct-set! s 1 9)
             (beru (struct-ref s 1))
             (beru s)))",
    );
    assert_eq!(out, "da\npoint\n2\n3\n9\n#<point 3 9>\nnil\n");
}

#[test]
fn native_string_ports() {
    if !tools_available() {
        return;
    }
    let out = run_program(
        r#"(zido ((p (open-output-string)))
           (in
             (write-to p 'a 1)
             (display-to p "x")
             (write-string p "y")
             (beru (get-output-string p))
             (beru (port? p))
             (close-port p)
             (beru (port? p))))"#,
    );
    assert_eq!(out, "\"a 1xy\"\nda\nda\nnil\n");

    let out = run_program(
        r#"(zido ((p (open-input-string "one\ntwo")))
           (in
             (beru (read-line p))
             (beru (read-line p))
             (beru (read-line p))
             (beru (read-char (open-input-string "A")))))"#,
    );
    assert_eq!(out, "\"one\"\n\"two\"\nnil\n#\\A\nnil\n");
}

#[test]
fn native_file_ports() {
    if !tools_available() {
        return;
    }
    let dir = tempdir();
    let path = dir.join("ports.txt");
    let source = format!(
        "(zido ((p (open-output-file \"{}\")))
           (in (write-string p \"hello\\nworld\") (close-port p)))
         (zido ((q (open-input-file \"{}\")))
           (in (beru (read-line q)) (beru (read-line q))))",
        path.display(),
        path.display()
    );
    let out = run_program(&source);
    assert_eq!(out, "\"hello\"\n\"world\"\nnil\n");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn native_variadic_fixed_plus_rest() {
    if !tools_available() {
        return;
    }
    let out = run_program(
        "(sada ((f (muhe (a b . rest) (celi a (celi b (lawa rest))))))) (f 1 2 3)",
    );
    assert_eq!(out, "6\n");
}

#[test]
fn native_variadic_pure_rest_and_recursion() {
    if !tools_available() {
        return;
    }
    let out = run_program(
        "(sada ((sum-list (muhe (lst)
            (ka (shato lst nya) 0 (celi (lawa lst) (sum-list (kucha lst))))))
          (sum (muhe args (sum-list args)))))
         (sum 1 2 3)",
    );
    assert_eq!(out, "6\n");
}

#[test]
fn native_variadic_dynamic_call() {
    if !tools_available() {
        return;
    }
    let out = run_program(
        "(sada ((f (muhe (a b . rest) (celi a (celi b (lawa rest)))))
          (call-it (muhe (fn) (fn 1 2 3)))))
         (call-it f)",
    );
    assert_eq!(out, "6\n");
}

#[test]
fn native_variadic_rejects_too_few_args() {
    if !tools_available() {
        return;
    }
    let dir = tempdir();
    let src = dir.join("variadic.mita");
    std::fs::write(&src, "(sada ((f (muhe (a b . rest) a)))) (f 1)").unwrap();
    let exe = dir.join("variadic");
    let result = build_files(
        &[src.display().to_string()],
        &BuildOptions {
            target: "x86_64-unknown-linux-gnu".into(),
            output: exe,
            emit_mlir: None,
            emit_object: false,
            keep_temps: false,
        },
    );
    let err = result.expect_err("expected variadic arity error");
    assert!(err.contains("at least 2"), "unexpected error: {err}");
}

#[test]
fn native_muhemovo_lambda_and_sada() {
    if !tools_available() {
        return;
    }
    let out = run_program("(muhemovo (muhe (x) (celi x 1)) 2)");
    assert_eq!(out, "3\n");

    let out = run_program("(sada ((f (muhe (x) (celi x 1))))) (muhemovo f 4)");
    assert_eq!(out, "5\n");
}

#[test]
fn native_muhemovo_variadic_and_dynamic() {
    if !tools_available() {
        return;
    }
    let out = run_program(
        "(sada ((f (muhe (a b . rest) (celi a (celi b (lawa rest)))))))
         (muhemovo f 1 2 3)",
    );
    assert_eq!(out, "6\n");

    let out = run_program(
        "(sada ((f (muhe (a b . rest) (celi a (celi b (lawa rest)))))
          (call-it (muhe (fn) (muhemovo fn 1 2 3)))))
         (call-it f)",
    );
    assert_eq!(out, "6\n");
}

#[test]
fn native_domusi_and_dalasi() {
    if !tools_available() {
        return;
    }
    let out = run_program(
        "(zido ((i 0))
           (in (domusi (aba i 5) (movo i (celi i 1))) i))",
    );
    assert_eq!(out, "5\n");

    let out = run_program(
        "(dalasi 2 ((1) 'one) ((2 3) 'two) (else 'other))",
    );
    assert_eq!(out, "two\n");

    let out = run_program(
        "(dalasi 9 ((1) 'one) ((2 3) 'two) (else 'other))",
    );
    assert_eq!(out, "other\n");
}

#[test]
fn embedded_targets_emit_elf_objects() {
    if !tools_available() {
        return;
    }
    let dir = tempdir();
    let src = dir.join("prog.mita");
    std::fs::write(&src, "(beru (celi 1 2))").unwrap();
    for target in [
        "esp32", "esp32s2", "esp32s3", "esp32c2", "esp32c3", "esp32c5",
        "esp32c6", "esp32c61", "esp32h2", "esp32h4", "esp32h21", "esp32p4",
    ] {
        let output = dir.join(format!("{}.o", target));
        build_files(
            &[src.display().to_string()],
            &BuildOptions {
                target: target.to_string(),
                output: output.clone(),
                emit_object: true,
                ..BuildOptions::default()
            },
        )
        .unwrap_or_else(|err| panic!("{}: {}", target, err));
        let bytes = std::fs::read(&output).unwrap();
        assert_eq!(&bytes[..4], b"\x7fELF", "{}", target);
    }
    let err = build_files(
        &[src.display().to_string()],
        &BuildOptions {
            target: "esp32c3".to_string(),
            output: dir.join("bad.o"),
            ..BuildOptions::default()
        },
    )
    .expect_err("missing --emit-object should fail");
    assert!(err.contains("ESP-IDF") || err.contains("IDF_PATH"), "{}", err);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn esp_idf_runtime_compiles_without_posix() {
    if !tool_exists("clang") {
        return;
    }
    let dir = tempdir();
    let output = dir.join("runtime.o");
    let status = Command::new("clang")
        .args([
            "-DMITA_ESP_IDF=1",
            "-I",
            "runtime",
            "-c",
            "runtime/mita_runtime.c",
            "-o",
        ])
        .arg(&output)
        .status()
        .unwrap();
    assert!(status.success(), "runtime did not compile for ESP-IDF");
    assert!(output.is_file());
    let _ = std::fs::remove_dir_all(&dir);
}
