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

fn build_with_libs(source: &str, libs: &[&str], target: &str) -> PathBuf {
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
    let mut inputs: Vec<String> = libs
        .iter()
        .map(|lib| root.join(lib).display().to_string())
        .collect();
    inputs.push(prog.display().to_string());
    build_files(
        &inputs,
        &BuildOptions {
            target: target.into(),
            output: exe.clone(),
            emit_mlir: None,
            emit_object: false,
            keep_temps: false,
        },
    )
    .unwrap();
    exe
}

fn build_and_run_with_libs(source: &str, libs: &[&str]) -> std::process::Output {
    let exe = build_with_libs(source, libs, "x86_64-unknown-linux-gnu");
    Command::new(&exe).output().unwrap()
}

fn build_and_run(source: &str) -> std::process::Output {
    build_and_run_with_libs(source, &["odomu/sys.mita"])
}

fn build_and_run_with_signals(source: &str) -> std::process::Output {
    build_and_run_with_libs(source, &["odomu/sys.mita", "odomu/signal.mita"])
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

#[test]
fn native_syscall_pads_missing_args() {
    if !tools_available() || !cfg!(target_arch = "x86_64") {
        return;
    }
    let out = build_and_run("(beru (syscall 39))");
    assert!(
        out.status.success(),
        "native syscall(39) failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let pid: i64 = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.trim().parse().ok())
        .next()
        .expect("getpid output");
    assert!(pid > 0);
}

#[test]
fn native_signal_handler_runs_closure() {
    if !tools_available() {
        return;
    }
    let out = build_and_run_with_signals(
        "(sigaction 10 (muhe (sig) (sys_exit 42)) 0) (raise_signal 10)",
    );
    assert_eq!(out.status.code(), Some(42));
}

#[test]
fn native_zero_arg_signal_handler() {
    if !tools_available() {
        return;
    }
    let out = build_and_run_with_signals(
        "(sigaction 10 (muhe () (sys_exit 43)) 0) (raise_signal 10)",
    );
    assert_eq!(out.status.code(), Some(43));
}

fn cross_enabled() -> bool {
    std::env::var("MITA_TEST_CROSS").as_deref() == Ok("1")
}

fn run_qemu(arch: &str, exe: &PathBuf) -> std::process::Output {
    let (qemu, sysroot) = if arch == "aarch64" {
        ("qemu-aarch64", "/usr/aarch64-linux-gnu")
    } else {
        ("qemu-riscv64", "/usr/riscv64-linux-gnu")
    };
    Command::new(qemu)
        .args(["-L", sysroot, exe.to_str().unwrap()])
        .output()
        .unwrap()
}

#[test]
fn native_sigaction_aarch64() {
    if !cross_enabled() {
        return;
    }
    let exe = build_with_libs(
        "(sigaction 10 (muhe (sig) (sys_exit 42)) 0) (raise_signal 10)",
        &["odomu/sys.mita", "odomu/signal.mita"],
        "aarch64-unknown-linux-gnu",
    );
    assert_eq!(run_qemu("aarch64", &exe).status.code(), Some(42));
}

#[test]
fn native_sigaction_riscv64() {
    if !cross_enabled() {
        return;
    }
    let exe = build_with_libs(
        "(sigaction 10 (muhe (sig) (sys_exit 42)) 0) (raise_signal 10)",
        &["odomu/sys.mita", "odomu/signal.mita"],
        "riscv64-unknown-linux-gnu",
    );
    assert_eq!(run_qemu("riscv64", &exe).status.code(), Some(42));
}
