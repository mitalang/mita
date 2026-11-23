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
    let out = run(&["tiga", "zido", &path]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let manifest = dir.join("mita.pkg");
    let main = dir.join("main.mita");
    assert!(manifest.is_file());
    assert!(main.is_file());
    assert!(std::fs::read_to_string(&manifest).unwrap().contains("path lib"));
    let before = std::fs::read_to_string(&main).unwrap();

    let out = run(&["tiga", "zido", &path]);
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

    let out = run(&["tiga", "domu", &dir.display().to_string()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out).trim(), "7");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pkg_run_defaults_to_main_mita() {
    let dir = tempdir();
    std::fs::write(dir.join("main.mita"), "(celi 1 2)").unwrap();
    std::fs::write(dir.join("mita.pkg"), "# no main directive\n").unwrap();
    let out = run(&["tiga", "domu", &dir.display().to_string()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "3\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pkg_errors_are_clean() {
    let dir = tempdir();
    let path = dir.display().to_string();

    let out = run(&["tiga", "domu", &path]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("mita.pkg"), "stderr: {}", stderr(&out));

    std::fs::write(dir.join("mita.pkg"), "bogus value\n").unwrap();
    let out = run(&["tiga", "domu", &path]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("unknown directive"),
        "stderr: {}",
        stderr(&out)
    );

    std::fs::write(dir.join("mita.pkg"), "main missing.mita\n").unwrap();
    let out = run(&["tiga", "domu", &path]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("main file not found"),
        "stderr: {}",
        stderr(&out)
    );

    let out = run(&["tiga", "wat"]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("unknown subcommand"),
        "stderr: {}",
        stderr(&out)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn write_package(registry: &std::path::Path, name: &str, version: &str, value: i64) {
    let dir = registry.join(name).join(version);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("a.mita"),
        format!("(tigasada a (sada ((value (muhe () {})))))", value),
    )
    .unwrap();
}

#[test]
fn pkg_install_resolves_versions_and_run_uses_the_lock() {
    let dir = tempdir();
    let registry = dir.join("registry");
    write_package(&registry, "liba", "1.0.0", 1);
    write_package(&registry, "liba", "1.2.0", 12);
    write_package(&registry, "liba", "2.0.0", 200);

    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("mita.pkg"),
        format!(
            "registry {}\ndep liba ^1.0.0\nmain app.mita\n",
            registry.display()
        ),
    )
    .unwrap();
    std::fs::write(
        project.join("app.mita"),
        "(movoin \"a.mita\")\n(a/value)\n",
    )
    .unwrap();

    let path = project.display().to_string();
    let out = run(&["tiga", "tomo", &path]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("installed liba 1.2.0"), "stdout: {text}");
    let lock = std::fs::read_to_string(project.join("mita.lock")).unwrap();
    assert!(lock.contains("liba 1.2.0"), "lock: {lock}");

    let out = run(&["tiga", "domu", &path]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out).trim(), "12");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pkg_run_requires_install_when_dependencies_exist() {
    let dir = tempdir();
    std::fs::write(dir.join("mita.pkg"), "dep missing ^1.0.0\n").unwrap();
    std::fs::write(dir.join("main.mita"), "1\n").unwrap();
    let out = run(&["tiga", "domu", &dir.display().to_string()]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("tiga tomo"),
        "stderr: {}",
        stderr(&out)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pkg_install_reports_registry_errors() {
    let dir = tempdir();
    let registry = dir.join("registry");
    std::fs::create_dir_all(&registry).unwrap();
    write_package(&registry, "liba", "1.0.0", 1);

    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("mita.pkg"),
        format!("registry {}\ndep nope ^1.0.0\n", registry.display()),
    )
    .unwrap();
    let out = run(&["tiga", "tomo", &project.display().to_string()]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("not found"), "stderr: {}", stderr(&out));

    std::fs::write(
        project.join("mita.pkg"),
        format!("registry {}\ndep liba ^9.0.0\n", registry.display()),
    )
    .unwrap();
    let out = run(&["tiga", "tomo", &project.display().to_string()]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("no version satisfies"),
        "stderr: {}",
        stderr(&out)
    );

    std::fs::write(project.join("mita.pkg"), "dep liba\n").unwrap();
    let out = run(&["tiga", "tomo", &project.display().to_string()]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("needs a version requirement"),
        "stderr: {}",
        stderr(&out)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pkg_install_downloads_a_tarball_registry() {
    if Command::new("curl").arg("--version").output().is_err()
        || Command::new("tar").arg("--version").output().is_err()
    {
        return;
    }
    let dir = tempdir();
    let registry = dir.join("registry");
    write_package(&registry, "liba", "1.2.0", 12);
    let archive = dir.join("registry.tar.gz");
    let status = Command::new("tar")
        .args(["-czf"])
        .arg(&archive)
        .arg("-C")
        .arg(&registry)
        .arg(".")
        .status()
        .unwrap();
    assert!(status.success());

    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("mita.pkg"),
        format!(
            "registry file://{}\ndep liba ^1.0.0\nmain app.mita\n",
            archive.display()
        ),
    )
    .unwrap();
    std::fs::write(project.join("app.mita"), "(movoin \"a.mita\")\n(a/value)\n").unwrap();

    let path = project.display().to_string();
    let out = run(&["tiga", "tomo", &path]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert!(
        stdout(&out).contains("installed liba 1.2.0"),
        "stdout: {}",
        stdout(&out)
    );
    let out = run(&["tiga", "domu", &path]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out).trim(), "12");
    let _ = std::fs::remove_dir_all(&dir);
}
