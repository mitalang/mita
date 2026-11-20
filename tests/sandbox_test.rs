use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_mita"))
        .args(args)
        .output()
        .expect("spawn mita")
}

fn stdout(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn stderr(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

fn temp_file(name: &str, content: &str) -> PathBuf {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "mita-sandbox-{}-{}-{}",
        std::process::id(),
        n,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, content).unwrap();
    path
}

#[test]
fn sandbox_keeps_pure_language_features() {
    let out = run(&["--sandbox", "-e", "(celi 1 2)"]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "3\n");

    let out = run(&["--sandbox", "-e", "(vector 1 2)"]);
    assert!(out.status.success());
    assert_eq!(stdout(&out), "#(1 2)\n");
}

#[test]
fn sandbox_blocks_dangerous_builtins() {
    for (source, name) in [
        ("(sys_system \"true\")", "sys_system"),
        ("(sys_read_file \"/etc/hostname\")", "sys_read_file"),
        ("(mite \"libm.so\" \"pow\" 2 3)", "mite"),
        ("(sys_connect \"127.0.0.1\" 1)", "sys_connect"),
        ("(sys_setenv \"X\" \"1\")", "sys_setenv"),
    ] {
        let out = run(&["--sandbox", "-e", source]);
        assert!(!out.status.success(), "source unexpectedly ran: {source}");
        let err = stderr(&out);
        assert!(err.contains("sandbox"), "source: {source}, stderr: {err}");
        assert!(err.contains(name), "source: {source}, stderr: {err}");
        assert!(stdout(&out).is_empty(), "stdout: {}", stdout(&out));
    }
}

#[test]
fn without_sandbox_the_same_calls_work() {
    let out = run(&["-e", "(sys_system \"exit 3\")"]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "3\n");

    let file = temp_file("read.txt", "hello");
    let source = format!("(sys_read_file \"{}\")", file.display());
    let out = run(&["-e", &source]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "\"hello\"\n");
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn sandbox_error_names_the_blocked_builtin() {
    let out = run(&["--sandbox", "-e", "(sys_mkdir \"/tmp/never\")"]);
    assert!(!out.status.success());
    let err = stderr(&out);
    assert!(err.contains("sys_mkdir"), "stderr: {err}");
    assert!(err.contains("disabled"), "stderr: {err}");
}
