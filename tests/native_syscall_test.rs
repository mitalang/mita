use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use mita::backend::build::{build_files, BuildOptions};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn tools_available() -> bool {
    ["mlir-translate", "llc", "clang", "ld.lld"]
        .iter()
        .all(|tool| {
            Command::new(tool)
                .arg("--version")
                .output()
                .map(|out| out.status.success())
                .unwrap_or(false)
        })
}

fn build_and_run(source: &str) -> std::process::Output {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "mita-native-syscall-{}-{}",
        std::process::id(),
        n
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let prog = dir.join("prog.mita");
    std::fs::write(&prog, source).unwrap();
    let exe = dir.join("prog");
    build_files(
        &[
            root.join("sys.mita").display().to_string(),
            prog.display().to_string(),
        ],
        &BuildOptions {
            target: "x86_64-unknown-linux-gnu".into(),
            output: exe.clone(),
            emit_mlir: None,
            keep_temps: false,
        },
    )
    .unwrap();
    Command::new(&exe).output().unwrap()
}

#[test]
fn native_getpid_and_raw_syscall_agree() {
    if !tools_available() {
        return;
    }
    let syscall_nr = if cfg!(target_arch = "x86_64") { 39 } else { 172 };
    let out = build_and_run(&format!(
        "(beru (getpid)) (beru (syscall {} 0 0 0 0 0 0))",
        syscall_nr
    ));
    assert!(
        out.status.success(),
        "native program failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let numbers: Vec<i64> = stdout
        .lines()
        .filter_map(|line| line.trim().parse::<i64>().ok())
        .collect();
    assert!(numbers.len() >= 2, "unexpected output: {}", stdout);
    let pid = numbers[numbers.len() - 2];
    let raw_pid = numbers[numbers.len() - 1];
    assert!(pid > 0);
    assert_eq!(pid, raw_pid);
}

#[test]
fn native_sys_exit_uses_process_exit() {
    if !tools_available() {
        return;
    }
    let out = build_and_run("(sys_exit 42)");
    assert_eq!(out.status.code(), Some(42));
}
