use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn run_mita_with_libs(source: &str, libs: &[&str]) -> Output {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "mita-syscall-{}-{}",
        std::process::id(),
        n
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let prog = dir.join("prog.mita");
    std::fs::write(&prog, source).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_mita"));
    for lib in libs {
        command.arg(root.join(lib));
    }
    command.arg(&prog).output().unwrap()
}

fn run_mita(source: &str) -> Output {
    run_mita_with_libs(source, &["odomu/sys.mita"])
}

fn run_mita_with_signals(source: &str) -> Output {
    run_mita_with_libs(source, &["odomu/sys.mita", "odomu/signal.mita"])
}

#[test]
fn getpid_and_raw_syscall_agree() {
    let syscall_nr = if cfg!(target_arch = "x86_64") { 39 } else { 172 };
    let out = run_mita(&format!(
        "(beru (getpid)) (beru (syscall {} 0 0 0 0 0 0))",
        syscall_nr
    ));
    assert!(
        out.status.success(),
        "mita failed:\n{}",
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
fn sys_exit_uses_process_exit() {
    let out = run_mita("(sys_exit 42)");
    assert_eq!(out.status.code(), Some(42));
}

#[test]
fn signal_handler_runs_mita_closure() {
    let out = run_mita_with_signals(
        "(sigaction 10 (muhe (sig) (sys_exit 42)) 0) (raise_signal 10)",
    );
    assert_eq!(out.status.code(), Some(42));
}

#[test]
fn zero_arg_signal_handler() {
    let out = run_mita_with_signals(
        "(sigaction 10 (muhe () (sys_exit 43)) 0) (raise_signal 10)",
    );
    assert_eq!(out.status.code(), Some(43));
}
