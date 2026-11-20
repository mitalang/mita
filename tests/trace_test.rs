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
        "mita-trace-{}-{}-{}",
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
fn traces_anonymous_lambda_calls_and_returns() {
    let out = run(&["--trace", "-e", "((muhe (x) (celi x 1)) 2)"]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "3\n");
    let err = stderr(&out);
    assert!(err.contains("-> lambda (1)"), "stderr: {err}");
    assert!(err.contains("<- lambda => 3"), "stderr: {err}");
}

#[test]
fn no_trace_output_without_the_flag() {
    let out = run(&["-e", "((muhe (x) (celi x 1)) 2)"]);
    assert!(out.status.success());
    assert_eq!(stdout(&out), "3\n");
    assert!(!stderr(&out).contains("->"), "stderr: {}", stderr(&out));
}

#[test]
fn traces_named_functions() {
    let file = temp_file(
        "named.mita",
        "(sada ((add1 (muhe (x) (celi x 1))))) (add1 4)",
    );
    let path = file.display().to_string();
    let out = run(&["--trace", &path]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let err = stderr(&out);
    assert!(err.contains("-> add1 (1)"), "stderr: {err}");
    assert!(err.contains("<- add1 => 5"), "stderr: {err}");
    assert!(stdout(&out).contains('5'), "stdout: {}", stdout(&out));
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn nested_calls_are_indented() {
    let out = run(&[
        "--trace",
        "-e",
        "((muhe (x) ((muhe (y) (celi x y)) 2)) 1)",
    ]);
    assert!(out.status.success());
    let err = stderr(&out);
    assert!(err.contains("  -> lambda (1)"), "stderr: {err}");
    assert!(err.contains("    -> lambda (1)"), "stderr: {err}");
    assert_eq!(stdout(&out), "3\n");
}
