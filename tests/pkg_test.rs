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

fn tempdir() -> PathBuf {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "mita-pkg-{}-{}-{}",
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
fn pkg_init_creates_a_skeleton_and_refuses_to_overwrite() {
    let dir = tempdir();
    let path = dir.display().to_string();
    let out = run(&["pkg", "init", &path]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let manifest = dir.join("mita.pkg");
    let main = dir.join("main.mita");
    assert!(manifest.is_file());
    assert!(main.is_file());
    assert!(std::fs::read_to_string(&manifest).unwrap().contains("path lib"));
    let before = std::fs::read_to_string(&main).unwrap();

    let out = run(&["pkg", "init", &path]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("already exists"));
    assert_eq!(std::fs::read_to_string(&main).unwrap(), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pkg_run_uses_manifest_paths_and_main() {
    let dir = tempdir();
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    std::fs::write(
        dir.join("lib/helper.mita"),
        "(tigasada helper (sada ((value (muhe () 7)))))",
    )
    .unwrap();
    std::fs::write(
        dir.join("app.mita"),
        "(movoin \"helper.mita\")\n(helper/value)",
    )
    .unwrap();
    std::fs::write(dir.join("mita.pkg"), "path lib\nmain app.mita\n").unwrap();

    let out = run(&["pkg", "run", &dir.display().to_string()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out).trim(), "7");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pkg_run_defaults_to_main_mita() {
    let dir = tempdir();
    std::fs::write(dir.join("main.mita"), "(celi 1 2)").unwrap();
    std::fs::write(dir.join("mita.pkg"), "# no main directive\n").unwrap();
    let out = run(&["pkg", "run", &dir.display().to_string()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "3\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pkg_errors_are_clean() {
    let dir = tempdir();
    let path = dir.display().to_string();

    let out = run(&["pkg", "run", &path]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("mita.pkg"), "stderr: {}", stderr(&out));

    std::fs::write(dir.join("mita.pkg"), "bogus value\n").unwrap();
    let out = run(&["pkg", "run", &path]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("unknown directive"),
        "stderr: {}",
        stderr(&out)
    );

    std::fs::write(dir.join("mita.pkg"), "main missing.mita\n").unwrap();
    let out = run(&["pkg", "run", &path]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("main file not found"),
        "stderr: {}",
        stderr(&out)
    );

    let out = run(&["pkg", "wat"]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("unknown subcommand"),
        "stderr: {}",
        stderr(&out)
    );
    let _ = std::fs::remove_dir_all(&dir);
}
