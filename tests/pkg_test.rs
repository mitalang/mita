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
    let manifest_text = std::fs::read_to_string(&manifest).unwrap();
    assert!(manifest_text.contains("(mita-package"), "{}", manifest_text);
    assert!(manifest_text.contains("(paths \"lib\")"), "{}", manifest_text);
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

fn write_package_with_deps(
    registry: &std::path::Path,
    name: &str,
    version: &str,
    value: i64,
    dependencies: &str,
) {
    let dir = registry.join("packages").join(name).join(version);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("a.mita"),
        format!("(tigasada a (sada ((value (muhe () {})))))", value),
    )
    .unwrap();
    let checksum = mita::pkg::checksum_dir(&dir).unwrap();
    let index = registry.join("index").join(name);
    std::fs::create_dir_all(index.parent().unwrap()).unwrap();
    let release = format!(
        "(release\n  (version \"{}\")\n  (checksum \"{}\")\n  (dependencies {})\n)\n",
        version, checksum, dependencies
    );
    let mut existing = std::fs::read_to_string(&index).unwrap_or_default();
    existing.push_str(&release);
    std::fs::write(index, existing).unwrap();
}

fn write_package(registry: &std::path::Path, name: &str, version: &str, value: i64) {
    write_package_with_deps(registry, name, version, value, "");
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
    assert!(lock.contains("(name \"liba\")"), "lock: {lock}");
    assert!(lock.contains("(version \"1.2.0\")"), "lock: {lock}");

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
fn pkg_v2_manifest_resolves_transitive_dependencies() {
    let dir = tempdir();
    let registry = dir.join("registry");
    write_package_with_deps(&registry, "libb", "1.0.0", 30, "");
    write_package_with_deps(
        &registry,
        "liba",
        "1.2.0",
        12,
        "(dep \"libb\" \"^1.0.0\")",
    );

    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("mita.pkg"),
        format!(
            "(mita-package\n  (name \"app\")\n  (version \"0.1.0\")\n  (main \"app.mita\")\n  (registry \"{}\")\n  (dependencies (dep \"liba\" \"^1.0.0\")))\n",
            registry.display()
        ),
    )
    .unwrap();
    std::fs::write(project.join("app.mita"), "(movoin \"a.mita\")\n(a/value)\n").unwrap();

    let out = run(&["tiga", "tomo", &project.display().to_string()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert!(stdout(&out).contains("liba"), "stdout: {}", stdout(&out));
    assert!(stdout(&out).contains("libb"), "stdout: {}", stdout(&out));

    let lock = std::fs::read_to_string(project.join("mita.lock")).unwrap();
    assert!(lock.contains("(name \"liba\")"), "lock: {lock}");
    assert!(lock.contains("(name \"libb\")"), "lock: {lock}");

    let out = run(&["tiga", "domu", &project.display().to_string()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out).trim(), "12");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pkg_v2_rejects_checksum_mismatches() {
    let dir = tempdir();
    let registry = dir.join("registry");
    write_package(&registry, "liba", "1.2.0", 12);

    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("mita.pkg"),
        format!(
            "(mita-package\n  (name \"app\")\n  (version \"0.1.0\")\n  (registry \"{}\")\n  (dependencies (dep \"liba\" \"^1.0.0\")))\n",
            registry.display()
        ),
    )
    .unwrap();
    std::fs::write(
        registry.join("packages/liba/1.2.0/a.mita"),
        "(tigasada a (sada ((value (muhe () 999)))))",
    )
    .unwrap();

    let out = run(&["tiga", "tomo", &project.display().to_string()]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("checksum mismatch"),
        "stderr: {}",
        stderr(&out)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pkg_tomo_keeps_the_lock_and_movo_updates_it() {
    let dir = tempdir();
    let registry = dir.join("registry");
    write_package(&registry, "liba", "1.2.0", 12);
    write_package(&registry, "liba", "1.3.0", 13);

    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("mita.pkg"),
        format!(
            "(mita-package\n  (name \"app\")\n  (registry \"{}\")\n  (dependencies (dep \"liba\" \"^1.0.0\")))\n",
            registry.display()
        ),
    )
    .unwrap();

    let out = run(&["tiga", "tomo", &project.display().to_string()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert!(stdout(&out).contains("liba 1.3.0"), "stdout: {}", stdout(&out));

    write_package(&registry, "liba", "1.4.0", 14);
    let out = run(&["tiga", "tomo", &project.display().to_string()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert!(stdout(&out).contains("liba 1.3.0"), "stdout: {}", stdout(&out));

    let out = run(&["tiga", "movo", &project.display().to_string()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert!(stdout(&out).contains("liba 1.4.0"), "stdout: {}", stdout(&out));

    let out = run(&["tiga", "tigasi", &project.display().to_string()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert!(stdout(&out).contains("liba 1.4.0"), "stdout: {}", stdout(&out));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pkg_v2_path_dependency_runs_without_copying() {
    let dir = tempdir();
    let package = dir.join("lib/foo");
    std::fs::create_dir_all(&package).unwrap();
    std::fs::write(
        package.join("mita.pkg"),
        "(mita-package\n  (name \"foo\")\n  (version \"0.1.0\"))\n",
    )
    .unwrap();
    std::fs::write(
        package.join("a.mita"),
        "(sada ((value (muhe () 42))))\n",
    )
    .unwrap();

    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("mita.pkg"),
        "(mita-package\n  (name \"app\")\n  (main \"app.mita\")\n  (dependencies (dep \"foo\" (path \"../lib/foo\"))))\n",
    )
    .unwrap();
    std::fs::write(project.join("app.mita"), "(movoin \"a.mita\")\n(value)\n").unwrap();

    let out = run(&["tiga", "tomo", &project.display().to_string()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let lock = std::fs::read_to_string(project.join("mita.lock")).unwrap();
    assert!(lock.contains("path+"), "lock: {lock}");

    let out = run(&["tiga", "domu", &project.display().to_string()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out).trim(), "42");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pkg_v2_rejects_old_registry_layout() {
    let dir = tempdir();
    let registry = dir.join("registry");
    let old = registry.join("liba").join("1.0.0");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("a.mita"), "(tigasada a (sada ((value (muhe () 1)))))").unwrap();

    let project = dir.join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("mita.pkg"),
        format!(
            "(mita-package\n  (name \"app\")\n  (registry \"{}\")\n  (dependencies (dep \"liba\" \"^1.0.0\")))\n",
            registry.display()
        ),
    )
    .unwrap();

    let out = run(&["tiga", "tomo", &project.display().to_string()]);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("not found"),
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

#[test]
fn pkg_search_lists_matching_registry_versions() {
    let dir = tempdir();
    let registry = dir.join("registry");
    write_package(&registry, "liba", "1.0.0", 1);
    write_package(&registry, "liba", "1.2.0", 12);
    write_package(&registry, "other", "2.0.0", 20);
    let project = dir.join("app");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("mita.pkg"),
        format!(
            "(mita-package (name \"app\") (registry \"{}\"))\n",
            registry.display()
        ),
    )
    .unwrap();

    let out = run(&[
        "tiga",
        "mitosi",
        "liba",
        &project.display().to_string(),
    ]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("liba 1.0.0 1.2.0"), "{}", text);
    assert!(!text.contains("other"), "{}", text);

    let out = run(&[
        "tiga",
        "mitosi",
        "missing",
        &project.display().to_string(),
    ]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert!(stdout(&out).contains("no packages matching"), "{}", stdout(&out));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pkg_publish_writes_package_and_index() {
    let dir = tempdir();
    let registry = dir.join("registry");
    let project = dir.join("mylib");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("main.mita"), "(sada ((value (muhe () 7))))\n").unwrap();
    std::fs::write(
        project.join("mita.pkg"),
        format!(
            "(mita-package (name \"mylib\") (version \"0.1.0\") (main \"main.mita\") (registry \"{}\"))\n",
            registry.display()
        ),
    )
    .unwrap();

    let out = run(&["tiga", "valomovo", &project.display().to_string()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert!(stdout(&out).contains("published mylib 0.1.0"), "{}", stdout(&out));
    assert!(registry.join("packages/mylib/0.1.0/main.mita").is_file());
    let index = std::fs::read_to_string(registry.join("index/mylib")).unwrap();
    assert!(index.contains("(version \"0.1.0\")"), "{}", index);
    assert!(index.contains("(checksum \"sha256:"), "{}", index);

    let out = run(&["tiga", "valomovo", &project.display().to_string()]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("already published"), "{}", stderr(&out));

    let out = run(&["tiga", "mitosi", "mylib", &project.display().to_string()]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert!(stdout(&out).contains("mylib 0.1.0"), "{}", stdout(&out));
    let _ = std::fs::remove_dir_all(&dir);
}
