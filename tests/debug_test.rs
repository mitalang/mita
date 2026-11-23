use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn tempdir() -> PathBuf {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "mita-debug-{}-{}-{}",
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

fn source_file(contents: &str) -> (PathBuf, PathBuf) {
    let dir = tempdir();
    let path = dir.join("prog.mita");
    std::fs::write(&path, contents).unwrap();
    (dir, path)
}

fn run(args: &[String], input: &str) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mita"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn mita");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn strings(out: &std::process::Output) -> (String, String) {
    (
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

#[test]
fn pauses_at_entry_and_source_breakpoints() {
    let (dir, path) = source_file("(celi 1\n  (celi 2 3))\n");
    let out = run(
        &[
            "--debug".into(),
            "--break".into(),
            "2".into(),
            path.display().to_string(),
        ],
        "bt\nc\nc\n",
    );
    let (stdout, stderr) = strings(&out);
    assert!(out.status.success(), "{stderr}");
    assert_eq!(stdout, "6\n");
    let first = format!("{}:1:", path.display());
    let second = format!("{}:2:", path.display());
    assert!(stderr.contains(&first), "{stderr}");
    assert!(stderr.contains(&second), "{stderr}");
    assert!(stderr.contains("stack:"), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn breakpoints_can_be_added_interactively() {
    let (dir, path) = source_file("(celi 1\n  (celi 2 3))\n");
    let out = run(
        &["--debug".into(), path.display().to_string()],
        "b 2\nc\nc\n",
    );
    let (stdout, stderr) = strings(&out);
    assert!(out.status.success(), "{stderr}");
    assert_eq!(stdout, "6\n");
    assert!(stderr.contains("breakpoint added at line 2"), "{stderr}");
    let second = format!("{}:2:", path.display());
    assert!(stderr.contains(&second), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn step_pauses_on_the_next_instruction() {
    let (dir, path) = source_file("(celi 1 2)\n");
    let out = run(&["--debug".into(), path.display().to_string()], "s\nc\n");
    let (stdout, stderr) = strings(&out);
    assert!(out.status.success(), "{stderr}");
    assert_eq!(stdout, "3\n");
    let first = format!("{}:1:", path.display());
    assert!(stderr.matches(&first).count() >= 2, "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn quit_exits_without_running_the_rest() {
    let (dir, path) = source_file("(celi 1 2)\n");
    let out = run(&["--debug".into(), path.display().to_string()], "q\n");
    let (stdout, stderr) = strings(&out);
    assert!(out.status.success(), "{stderr}");
    assert!(stdout.is_empty(), "{stdout}");
    let first = format!("{}:1:", path.display());
    assert!(stderr.contains(&first), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn debug_output_includes_file_names() {
    let (dir, _) = source_file("");
    let imported = dir.join("b.mita");
    std::fs::write(
        &imported,
        "(sada ((inner (muhe ()\n  (celi 1 2)))))",
    )
    .unwrap();
    let main = dir.join("a.mita");
    std::fs::write(
        &main,
        format!("(movoin \"{}\")\n(inner)\n", imported.display()),
    )
    .unwrap();
    let out = run(
        &[
            "--debug".into(),
            "--break".into(),
            "2".into(),
            main.display().to_string(),
        ],
        "c\nc\nbt\nq\n",
    );
    let (stdout, stderr) = strings(&out);
    assert!(out.status.success(), "{stderr}");
    assert!(stdout.is_empty(), "{stdout}");
    let main_break = format!("{}:2:", main.display());
    let imported_break = format!("{}:2:", imported.display());
    assert!(stderr.contains(&main_break), "{stderr}");
    assert!(stderr.contains(&imported_break), "{stderr}");
    assert!(stderr.contains("in inner"), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn invalid_breakpoint_arguments_are_clean() {
    let (dir, path) = source_file("(celi 1 2)\n");
    let out = run(
        &["--debug".into(), "--break".into(), "nope".into(), path.display().to_string()],
        "",
    );
    let (_, stderr) = strings(&out);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr.contains("invalid breakpoint"), "{stderr}");

    let out = run(&["--debug".into(), "--break".into()], "");
    let (_, stderr) = strings(&out);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr.contains("requires a line"), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}
