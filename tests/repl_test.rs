use std::io::Write;
use std::process::{Command, Stdio};

fn run_stdin(input: &str) -> (String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mita"))
        .args(["-doprompt", "0"])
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
    let out = child.wait_with_output().unwrap();
    (
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

#[test]
fn multiline_forms_are_buffered_until_complete() {
    let (stdout, stderr) = run_stdin("(in\n  (celi 1 2)\n  (celi 3 4))\n");
    assert_eq!(stdout, "7\n");
    assert!(stderr.is_empty(), "stderr: {stderr}");
}

#[test]
fn single_line_forms_still_run_separately() {
    let (stdout, _) = run_stdin("(celi 1 2)\n(celi 3 4)\n");
    assert_eq!(stdout, "3\n7\n");
}

#[test]
fn parens_in_strings_and_comments_do_not_confuse_the_repl() {
    let (stdout, _) = run_stdin("(beru \")\")\n(celi 1 2) ; )\n#| ) |# (celi 3 4)\n");
    assert!(stdout.contains(")"), "stdout: {stdout}");
    assert!(stdout.contains('3'), "stdout: {stdout}");
    assert!(stdout.contains('7'), "stdout: {stdout}");
}

#[test]
fn continuation_prompt_is_used_for_multiline_forms() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mita"))
        .args(["-doprompt", "1"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn mita");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"(in\n (celi 1 2)\n (celi 3 4))\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("... "), "stdout: {stdout}");
    assert!(stdout.contains('7'), "stdout: {stdout}");
}

#[test]
fn history_repeats_previous_forms() {
    let (stdout, stderr) = run_stdin("(celi 1 2)\n!!\n(celi 3 4)\n!1\n");
    assert_eq!(stdout, "3\n3\n7\n3\n");
    assert!(stderr.is_empty(), "stderr: {stderr}");
}

#[test]
fn history_handles_multiline_forms() {
    let (stdout, _) = run_stdin("(in\n (celi 1 2)\n (celi 3 4))\n!!\n");
    assert_eq!(stdout, "7\n7\n");
}

#[test]
fn missing_history_is_reported_and_the_repl_continues() {
    let (stdout, stderr) = run_stdin("!!\n(celi 1 2)\n");
    assert_eq!(stdout, "3\n");
    assert!(stderr.contains("no history"), "stderr: {stderr}");
}

#[test]
fn question_mark_lists_completions() {
    let (stdout, stderr) = run_stdin("?tiga\n");
    assert!(stdout.contains("tigadala"), "stdout: {stdout}");
    assert!(stdout.contains("tigasada"), "stdout: {stdout}");
    assert!(stderr.is_empty(), "stderr: {stderr}");
}

#[test]
fn unmatched_closing_paren_is_reported_and_skipped() {
    let (stdout, stderr) = run_stdin("(celi 1 2))\n(celi 3 4)\n");
    assert_eq!(stdout, "7\n");
    assert!(stderr.contains("unmatched"), "stderr: {stderr}");
}

#[test]
fn unclosed_paren_at_eof_is_reported() {
    let (stdout, stderr) = run_stdin("(celi 1 2");
    assert!(stdout.is_empty(), "stdout: {stdout}");
    assert!(stderr.contains("unclosed"), "stderr: {stderr}");
}

#[test]
fn domu_subcommand_runs_expressions() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_mita"))
        .args(["domu", "-e", "(celi 1 2)"])
        .output()
        .expect("spawn mita domu");
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), "3\n");
}
