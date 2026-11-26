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
        "mita-cli-{}-{}-{}",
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
fn help_and_version_exit_zero() {
    let out = run(&["--help"]);
    assert!(out.status.success());
    assert!(stdout(&out).contains("usage: mita"));
    assert!(stdout(&out).contains("-e <expr>"));

    let out = run(&["--version"]);
    assert!(out.status.success());
    assert!(stdout(&out).starts_with("mita "));
    assert!(stdout(&out).contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn eval_prints_one_or_more_expressions() {
    let out = run(&["-e", "(celi 1 2)"]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out).trim(), "3");

    let out = run(&["-e", "(celi 1 2)", "-e", "(celi 3 4)"]);
    assert!(out.status.success());
    assert_eq!(stdout(&out), "3\n7\n");
}

#[test]
fn file_and_eval_actions_run_in_order() {
    let file = temp_file("order.mita", "(movo x 5)");
    let path = file.display().to_string();
    let out = run(&[&path, "-e", "(celi x 2)"]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "5\n7\n");
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn directory_loads_all_mita_files_in_sorted_order() {
    let first = temp_file("01-first.mita", "(movo x 1)");
    let dir = first.parent().unwrap().to_path_buf();
    std::fs::write(dir.join("02-second.mita"), "(movo y (celi x 1))").unwrap();
    std::fs::write(dir.join("notes.txt"), "(gusha 1 0)").unwrap();
    std::fs::create_dir(dir.join("nested")).unwrap();
    std::fs::write(dir.join("nested/03-nested.mita"), "(gusha 1 0)").unwrap();

    let out = run(&[dir.to_str().unwrap()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "1\n2\n");

    let out = run(&["domu", dir.to_str().unwrap()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "1\n2\n");

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn directory_orders_modules_by_imports() {
    let a = temp_file("a.mita", "");
    let dir = a.parent().unwrap().to_path_buf();
    std::fs::write(
        &a,
        "(movoin \"b.mita\")\n(movo a (celi b 1))\n",
    )
    .unwrap();
    std::fs::write(dir.join("b.mita"), "(movo b 1)\n").unwrap();

    let out = run(&[dir.to_str().unwrap()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "1\n2\n");

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn directory_rejects_circular_imports_before_running() {
    let c = temp_file("c.mita", "");
    let dir = c.parent().unwrap().to_path_buf();
    std::fs::write(
        &c,
        "(display \"C\")\n(movoin \"d.mita\")\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("d.mita"),
        "(display \"D\")\n(movoin \"c.mita\")\n",
    )
    .unwrap();

    let out = run(&[dir.to_str().unwrap()]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("circular import"),
        "stderr: {}",
        stderr(&out)
    );
    assert_eq!(stdout(&out), "");

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn directory_without_mita_files_errors() {
    let file = temp_file("notes.txt", "no mita files here");
    let dir = file.parent().unwrap().to_path_buf();

    let out = run(&[dir.to_str().unwrap()]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("no .mita files"),
        "stderr: {}",
        stderr(&out)
    );

    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(not(feature = "nyaodumo"))]
#[test]
fn embedded_stdlib_is_available_by_default() {
    let out = run(&["-e", "(lawakucha '(1 2 3))"]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out).trim(), "2");
}

#[cfg(feature = "nyaodumo")]
#[test]
fn nyaodumo_build_has_no_stdlib() {
    let out = run(&["-e", "(lawakucha '(1 2 3))"]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("lawakucha"),
        "stderr: {}",
        stderr(&out)
    );

    let out = run(&["-e", "(celi 1 2)"]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out).trim(), "3");
}

#[test]
fn eval_errors_exit_nonzero() {
    let out = run(&["-e", "(celi 1"]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("bad token"),
        "stderr: {}",
        stderr(&out)
    );

    let out = run(&["-e", "(gusha 1 0)"]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("div 0"), "stderr: {}", stderr(&out));

    let out = run(&["-e"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("-e requires an expression"));
}
