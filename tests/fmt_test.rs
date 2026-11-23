use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn run_stdin(args: &[&str], input: &str) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mita"))
        .arg("dada")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn mita dada");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_mita"))
        .arg("dada")
        .args(args)
        .output()
        .expect("spawn mita dada")
}

fn stdout(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn stderr(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

fn tempdir() -> PathBuf {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "mita-fmt-{}-{}-{}",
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

#[test]
fn formats_stdin_and_preserves_comments_and_strings() {
    let out = run_stdin(
        &[],
        "(in\n(celi  1 \"a  b\") ; keep\n#| block |#\n(celi 2 3))",
    );
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "(in\n  (celi 1 \"a  b\") ; keep\n  #| block |#\n  (celi 2 3))\n"
    );
}

#[test]
fn check_reports_unformatted_files_and_passes_formatted_ones() {
    let dir = tempdir();
    let path = dir.join("app.mita");
    std::fs::write(&path, "(celi  1 2)\n").unwrap();
    let file = path.display().to_string();

    let out = run(&["--check", &file]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(stdout(&out).trim(), file);

    let out = run(&["--write", &file]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "(celi 1 2)\n");

    let out = run(&["--check", &file]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert!(stdout(&out).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn write_is_idempotent_and_formats_multiple_files() {
    let dir = tempdir();
    let a = dir.join("a.mita");
    let b = dir.join("b.mita");
    std::fs::write(&a, "(celi 1 2)(celi 3 4)\n").unwrap();
    std::fs::write(&b, "(in\n(celi 5 6))\n").unwrap();
    let out = run(&["-w", &a.display().to_string(), &b.display().to_string()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(
        std::fs::read_to_string(&a).unwrap(),
        "(celi 1 2)\n(celi 3 4)\n"
    );
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "(in\n  (celi 5 6))\n");

    let before = std::fs::read_to_string(&a).unwrap();
    let out = run(&["-w", &a.display().to_string()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(std::fs::read_to_string(&a).unwrap(), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unterminated_input_is_reported() {
    let out = run_stdin(&[], "(celi 1 \"oops");
    assert!(!out.status.success());
    assert!(stderr(&out).contains("unterminated string"));

    let out = run_stdin(&[], "#| oops");
    assert!(!out.status.success());
    assert!(stderr(&out).contains("unterminated block comment"));
}

#[test]
fn option_errors_are_clean() {
    let out = run(&["--check", "--write", "x.mita"]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("cannot be combined"));

    let out = run(&["--wat"]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("unknown option"));

    let out = run(&["--write"]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("requires a file"));
}

#[test]
fn formatted_source_still_runs() {
    let source = "(in\n(celi  1 2)\n(celi 3 4))";
    let formatted = stdout(&run_stdin(&[], source));
    assert_eq!(formatted, "(in\n  (celi 1 2)\n  (celi 3 4))\n");

    let dir = tempdir();
    let path = dir.join("app.mita");
    std::fs::write(&path, &formatted).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_mita"))
        .arg(&path)
        .output()
        .expect("spawn mita");
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "7\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_final_newline_is_normalized() {
    let out = run_stdin(&[], "(celi 1 2)");
    assert!(out.status.success());
    assert_eq!(stdout(&out), "(celi 1 2)\n");
}
