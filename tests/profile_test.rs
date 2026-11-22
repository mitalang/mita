use std::process::Command;

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_mita"))
        .args(args)
        .output()
        .expect("spawn mita")
}

fn stderr(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

#[test]
fn profile_counts_recursive_calls() {
    let out = run(&[
        "--profile",
        "-e",
        "(sada ((f (muhe (n) (ka (shato n 0) 0 (f (lata n 1))))))) (f 3)",
    ]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let err = stderr(&out);
    assert!(err.contains("profile:"), "stderr: {err}");
    assert!(err.contains("4 f"), "stderr: {err}");
}

#[test]
fn profile_counts_calls_through_muhemovo() {
    let out = run(&["--profile", "-e", "(muhemovo (muhe () 1))"]);
    assert!(out.status.success());
    let err = stderr(&out);
    assert!(err.contains("1 lambda"), "stderr: {err}");
}

#[test]
fn profile_reports_no_calls_and_is_absent_without_the_flag() {
    let out = run(&["--profile", "-e", "(celi 1 2)"]);
    assert!(out.status.success());
    assert!(stderr(&out).contains("no closure calls"));

    let out = run(&["-e", "(muhemovo (muhe () 1))"]);
    assert!(out.status.success());
    assert!(!stderr(&out).contains("profile:"), "stderr: {}", stderr(&out));
}
