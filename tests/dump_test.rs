use std::process::Command;

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_mita"))
        .args(args)
        .output()
        .expect("spawn mita")
}

fn stdout(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn dumps_top_level_bytecode_and_still_runs() {
    let out = run(&["--dump-bytecode", "-e", "(celi 1 2)"]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(text.contains("; function __toplevel__"), "stdout: {text}");
    assert!(text.contains("CALL"), "stdout: {text}");
    assert!(text.trim_end().ends_with('3'), "stdout: {text}");
}

#[test]
fn dumps_named_and_nested_functions() {
    let out = run(&[
        "--dump-bytecode",
        "-e",
        "(sada ((outer (muhe () (muhe () 5))))) (muhemovo (outer))",
    ]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(text.contains("; function __toplevel__"), "stdout: {text}");
    assert!(text.contains("; function outer"), "stdout: {text}");
    assert!(text.contains("; function lambda"), "stdout: {text}");
    assert!(text.trim_end().ends_with('5'), "stdout: {text}");
}

#[test]
fn no_dump_without_the_flag() {
    let out = run(&["-e", "(celi 1 2)"]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(!text.contains("; function"), "stdout: {text}");
    assert_eq!(text, "3\n");
}

#[test]
fn dump_flag_works_with_files() {
    let dir = std::env::temp_dir().join(format!(
        "mita-dump-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("prog.mita");
    std::fs::write(&path, "(sada ((f (muhe (x) (celi x 1))))) (f 2)").unwrap();
    let out = run(&["--dump-bytecode", &path.display().to_string()]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(text.contains("; function f"), "stdout: {text}");
    assert!(text.trim_end().ends_with('3'), "stdout: {text}");
    let _ = std::fs::remove_dir_all(&dir);
}
