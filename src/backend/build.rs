//! Native build pipeline: MITA source -> MLIR -> LLVM IR -> object -> ELF.
//!
//! `build_files` parses the inputs, generates LLVM-dialect MLIR, then drives
//! `mlir-translate`, `llc`, and `clang` + `lld` (which also compile the
//! embedded runtime and link the final executable). The runtime sources are
//! embedded with `include_str!` so the `mita` binary has no install-time
//! dependency on the repository layout.

use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::backend::idf::IdfConfig;
use crate::expr::Expr;

const RUNTIME_C: &str = include_str!("../../runtime/mita_runtime.c");
const RUNTIME_H: &str = include_str!("../../runtime/mita_runtime.h");

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct BuildOptions {
    pub target: String,
    pub output: PathBuf,
    pub emit_mlir: Option<PathBuf>,
    pub emit_object: bool,
    pub keep_temps: bool,
}

impl Default for BuildOptions {
    fn default() -> Self {
        BuildOptions {
            target: "x86_64-unknown-linux-gnu".to_string(),
            output: PathBuf::from("a.out"),
            emit_mlir: None,
            emit_object: false,
            keep_temps: false,
        }
    }
}

/// Embedded ESP32-family targets. These emit relocatable objects for an
/// ESP-IDF build; bootable images require ESP-IDF and per-chip linker scripts.
fn embedded_target(target: &str) -> Option<(&'static str, &'static str, &'static str)> {
    match target {
        "esp32" => Some(("xtensa-esp32-elf", "", "esp32")),
        "esp32s2" => Some(("xtensa-esp32s2-elf", "", "esp32s2")),
        "esp32s3" => Some(("xtensa-esp32s3-elf", "", "esp32s3")),
        "esp32c2" => Some(("riscv32-esp-elf", "+m,+c", "esp32c2")),
        "esp32c3" => Some(("riscv32-esp-elf", "+m,+c", "esp32c3")),
        "esp32c5" => Some(("riscv32-esp-elf", "+m,+a,+c", "esp32c5")),
        "esp32c6" => Some(("riscv32-esp-elf", "+m,+a,+c", "esp32c6")),
        "esp32c61" => Some(("riscv32-esp-elf", "+m,+c", "esp32c61")),
        "esp32h2" => Some(("riscv32-esp-elf", "+m,+a,+c", "esp32h2")),
        "esp32h4" => Some(("riscv32-esp-elf", "+m,+a,+c", "esp32h4")),
        "esp32h21" => Some(("riscv32-esp-elf", "+m,+a,+c", "esp32h21")),
        "esp32p4" => Some(("riscv32-esp-elf", "+m,+a,+f,+c", "esp32p4")),
        _ => None,
    }
}

/// Parse and build a set of `.mita` source files into `opts.output`.
pub fn build_files(inputs: &[String], opts: &BuildOptions) -> Result<(), String> {
    let mut exprs: Vec<Rc<Expr>> = Vec::new();
    for input in inputs {
        let content = std::fs::read_to_string(input)
            .map_err(|e| format!("failed to read '{}': {}", input, e))?;
        let parsed = parse_source(&content)
            .map_err(|e| format!("{}: {}", input, e))?;
        exprs.extend(parsed);
    }

    let mlir = crate::backend::mlir::compile(&exprs)?;

    if let Some(path) = &opts.emit_mlir {
        std::fs::write(path, &mlir)
            .map_err(|e| format!("failed to write MLIR to '{}': {}", path.display(), e))?;
    }

    let mlir_translate = find_tool("MLIR_TRANSLATE", "mlir-translate", "apt install mlir-19-tools")?;
    let llc = find_tool("LLC", "llc", "install the llvm toolchain")?;
    let clang = find_tool("CLANG", "clang", "install clang/LLVM")?;
    let lld = find_tool("LLD", "ld.lld", "install lld/LLVM")?;
    let lld_dir = std::path::Path::new(&lld)
        .parent()
        .ok_or_else(|| format!("cannot determine lld directory from '{}'", lld))?;
    let embedded = embedded_target(&opts.target);
    if let Some((triple, features, chip)) = embedded {
        if !opts.emit_object {
            let idf = IdfConfig::discover()?;
            return build_esp_idf_project(inputs, opts, triple, features, chip, &idf);
        }
    }
    let clang_args = if embedded.is_none() {
        clang_target_args(&opts.target, lld_dir)?
    } else {
        Vec::new()
    };

    let tmp = temp_dir();
    std::fs::create_dir_all(&tmp)
        .map_err(|e| format!("failed to create temp dir '{}': {}", tmp.display(), e))?;

    if opts.keep_temps {
        eprintln!("mita: keeping temporary files in {}", tmp.display());
    }

    let runtime_c = tmp.join("mita_runtime.c");
    let runtime_h = tmp.join("mita_runtime.h");
    std::fs::write(&runtime_c, RUNTIME_C)
        .map_err(|e| format!("failed to write runtime C: {}", e))?;
    std::fs::write(&runtime_h, RUNTIME_H)
        .map_err(|e| format!("failed to write runtime header: {}", e))?;

    let mlir_path = tmp.join("prog.mlir");
    let ll_path = tmp.join("prog.ll");
    let obj_path = tmp.join("prog.o");
    let runtime_obj = tmp.join("runtime.o");
    std::fs::write(&mlir_path, &mlir)
        .map_err(|e| format!("failed to write MLIR: {}", e))?;

    let result = (|| -> Result<(), String> {
        run(
            Command::new(&mlir_translate).args([
                "--mlir-to-llvmir",
                mlir_path.to_str().unwrap(),
                "-o",
                ll_path.to_str().unwrap(),
            ]),
            "mlir-translate",
        )?;

        let (triple, features) = if let Some((triple, features, _)) = embedded {
            (triple, features)
        } else {
            (opts.target.as_str(), "")
        };
        let mut llc_args = vec![
            "-O2".to_string(),
            "-filetype=obj".to_string(),
            format!("-mtriple={}", triple),
            if embedded.is_some() {
                "-relocation-model=static".to_string()
            } else {
                "-relocation-model=pic".to_string()
            },
        ];
        if !features.is_empty() {
            llc_args.push(format!("-mattr={}", features));
        } else {
            llc_args.extend(llc_target_args(&opts.target));
        }
        llc_args.push(ll_path.to_str().unwrap().to_string());
        llc_args.push("-o".to_string());
        llc_args.push(obj_path.to_str().unwrap().to_string());

        run(Command::new(&llc).args(&llc_args), "llc")?;

        if embedded.is_some() {
            std::fs::copy(&obj_path, &opts.output)
                .map_err(|err| format!("cannot write {}: {}", opts.output.display(), err))?;
            return Ok(());
        }

        run(
            Command::new(&clang).args(&clang_args).args([
                "-c",
                runtime_c.to_str().unwrap(),
                "-o",
                runtime_obj.to_str().unwrap(),
            ]),
            "clang (runtime)",
        )?;

        run(
            Command::new(&clang).args(&clang_args).args([
                obj_path.to_str().unwrap(),
                runtime_obj.to_str().unwrap(),
                "-o",
                opts.output.to_str().unwrap(),
                "-ldl",
            ]),
            "clang/lld (link)",
        )?;

        Ok(())
    })();

    if !opts.keep_temps {
        let _ = std::fs::remove_dir_all(&tmp);
    }

    result
}

/// CLI entry point for `mita sada ...`. `args` excludes the `build` token.
pub fn run_cli(args: &[String]) -> Result<(), String> {
    let mut opts = BuildOptions::default();
    let mut inputs: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--target" => {
                i += 1;
                if i >= args.len() {
                    return Err("--target requires a value".to_string());
                }
                opts.target = args[i].clone();
            }
            "--emit-object" => opts.emit_object = true,
            "--emit-mlir" => {
                i += 1;
                if i >= args.len() {
                    return Err("--emit-mlir requires a path".to_string());
                }
                opts.emit_mlir = Some(PathBuf::from(&args[i]));
            }
            "--keep-temps" => opts.keep_temps = true,
            "-o" => {
                i += 1;
                if i >= args.len() {
                    return Err("-o requires a path".to_string());
                }
                opts.output = PathBuf::from(&args[i]);
            }
            flag if flag.starts_with('-') && flag != "-" => {
                return Err(format!("unknown option: {}", flag));
            }
            input => inputs.push(input.to_string()),
        }
        i += 1;
    }

    if inputs.is_empty() {
        return Err("no input files".to_string());
    }

    build_files(&inputs, &opts)
}

/// Generates an ESP-IDF project around a relocatable MITA object and invokes
/// `idf.py` from the environment-resolved ESP-IDF installation.
fn build_esp_idf_project(
    inputs: &[String],
    opts: &BuildOptions,
    triple: &str,
    features: &str,
    chip: &str,
    idf: &IdfConfig,
) -> Result<(), String> {
    let project = &opts.output;
    if project.exists() && !project.is_dir() {
        return Err(format!(
            "ESP-IDF output '{}' must be a project directory",
            project.display()
        ));
    }
    let main = project.join("main");
    std::fs::create_dir_all(&main)
        .map_err(|err| format!("cannot create {}: {}", main.display(), err))?;
    let object = main.join("mita_app.o");
    let mut object_opts = opts.clone();
    object_opts.emit_object = true;
    object_opts.output = object.clone();
    build_files(inputs, &object_opts)?;

    std::fs::write(main.join("mita_runtime.c"), RUNTIME_C)
        .map_err(|err| format!("cannot write runtime: {}", err))?;
    std::fs::write(main.join("mita_runtime.h"), RUNTIME_H)
        .map_err(|err| format!("cannot write runtime header: {}", err))?;
    std::fs::write(
        main.join("mita_start.c"),
        "#include <stdint.h>\nextern int main(int argc, char **argv);\nvoid app_main(void) { (void)main(0, 0); }\n",
    )
    .map_err(|err| format!("cannot write app_main wrapper: {}", err))?;
    std::fs::write(
        project.join("CMakeLists.txt"),
        "cmake_minimum_required(VERSION 3.16)\ninclude($ENV{IDF_PATH}/tools/cmake/project.cmake)\nproject(mita_app)\n",
    )
    .map_err(|err| format!("cannot write CMakeLists.txt: {}", err))?;
    std::fs::write(
        main.join("CMakeLists.txt"),
        "idf_component_register(SRCS \"mita_runtime.c\" \"mita_start.c\" INCLUDE_DIRS \".\")\n\
target_compile_definitions(${COMPONENT_LIB} PRIVATE MITA_ESP_IDF=1)\n\
add_library(mita_app_object OBJECT IMPORTED)\n\
set_target_properties(mita_app_object PROPERTIES IMPORTED_OBJECTS \"${CMAKE_CURRENT_LIST_DIR}/mita_app.o\")\n\
target_link_libraries(${COMPONENT_LIB} INTERFACE mita_app_object)\n",
    )
    .map_err(|err| format!("cannot write component CMakeLists.txt: {}", err))?;
    std::fs::write(
        project.join("sdkconfig.defaults"),
        "CONFIG_ESP_MAIN_TASK_STACK_SIZE=32768\nCONFIG_ESP_SYSTEM_EVENT_TASK_STACK_SIZE=4096\nCONFIG_FREERTOS_HZ=1000\n",
    )
    .map_err(|err| format!("cannot write sdkconfig.defaults: {}", err))?;

    eprintln!(
        "mita: ESP-IDF target {} (triple {}, attrs {}) -> {}",
        chip,
        triple,
        if features.is_empty() { "default" } else { features },
        project.display()
    );
    let status = idf
        .idf_command()
        .current_dir(project)
        .args(["set-target", chip, "build"])
        .status()
        .map_err(|err| format!("cannot run idf.py: {}", err))?;
    if !status.success() {
        return Err(format!("idf.py build failed for {}", chip));
    }
    let build = project.join("build");
    if build.is_dir() {
        eprintln!("mita: ESP-IDF build output is in {}", build.display());
    }
    Ok(())
}

/// Builds the target-specific `clang` arguments used for both runtime
/// compilation and final linking. No external `cc`/`gcc` executable is used;
/// clang drives `lld` for the link, and cross sysroot headers/libraries come
/// from the installed target libc packages.
fn clang_target_args(target: &str, lld_dir: &std::path::Path) -> Result<Vec<String>, String> {
    let mut args = vec![
        format!("-B{}", lld_dir.display()),
        "-fuse-ld=lld".to_string(),
    ];

    match target {
        "x86_64-unknown-linux-gnu" => {}
        "aarch64-unknown-linux-gnu" => add_cross_args("aarch64-linux-gnu", target, &mut args)?,
        "riscv64-unknown-linux-gnu" => {
            add_cross_args("riscv64-linux-gnu", target, &mut args)?;
            // Match Debian's hard-double-float riscv64 ABI.
            args.push("-march=rv64imafdc".to_string());
            args.push("-mabi=lp64d".to_string());
        }
        other => {
            return Err(format!(
                "target '{}' is not yet supported (supported: x86_64-unknown-linux-gnu, aarch64-unknown-linux-gnu, riscv64-unknown-linux-gnu)",
                other
            ))
        }
    }

    Ok(args)
}

fn add_cross_args(
    prefix: &str,
    target: &str,
    args: &mut Vec<String>,
) -> Result<(), String> {
    let sysroot = std::path::PathBuf::from(format!("/usr/{}", prefix));
    let include = sysroot.join("include");
    let lib = sysroot.join("lib");
    if !include.exists() || !lib.exists() {
        return Err(format!(
            "missing cross sysroot '{}' for {} (install libc6-dev-{}-cross)",
            sysroot.display(),
            target,
            prefix
        ));
    }

    let gcc_dir = find_gcc_cross_dir(prefix)?;
    args.push(format!("--target={}", target));
    args.push("-isystem".to_string());
    args.push(include.display().to_string());
    args.push(format!("-L{}", lib.display()));
    args.push(format!("-B{}", gcc_dir.display()));
    Ok(())
}

/// Finds the newest `/usr/lib/gcc-cross/<prefix>/<version>` directory. clang
/// needs it for `crtbegin*.o`/`crtend*.o` and `libgcc`; no gcc executable is
/// invoked. The target libc/libgcc runtime packages still provide these.
fn find_gcc_cross_dir(prefix: &str) -> Result<std::path::PathBuf, String> {
    let base = std::path::Path::new("/usr/lib/gcc-cross").join(prefix);
    let mut versions: Vec<(u64, std::path::PathBuf)> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&base) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = path
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            if let Ok(version) = name.parse::<u64>() {
                versions.push((version, path));
            }
        }
    }
    versions.sort_by_key(|(version, _)| *version);
    versions
        .pop()
        .map(|(_, path)| path)
        .ok_or_else(|| {
            format!(
                "missing cross GCC runtime under '{}' (install libgcc-*-dev-{}-cross)",
                base.display(),
                prefix
            )
        })
}

/// Extra `llc` feature flags needed to match the target clang/sysroot ABI.
fn llc_target_args(target: &str) -> Vec<String> {
    match target {
        // LLVM's bare riscv64 triple defaults to soft-float `rv64i`, but the
        // Debian riscv64 sysroot is hard double-float (`rv64imafdc`/`lp64d`).
        // Keep the generated object and clang runtime ABI consistent.
        "riscv64-unknown-linux-gnu" => vec!["-mattr=+m,+a,+f,+d,+c".to_string()],
        _ => vec![],
    }
}

/// Discovers a tool: `$env_var` -> PATH -> `/usr/lib/llvm-*/bin/`.
fn find_tool(env_var: &str, name: &str, hint: &str) -> Result<String, String> {
    if let Ok(p) = std::env::var(env_var) {
        if !p.trim().is_empty() {
            return Ok(p);
        }
    }
    if let Some(p) = which_in_path(name) {
        return Ok(p.to_string_lossy().into_owned());
    }
    if let Ok(entries) = std::fs::read_dir("/usr/lib") {
        for entry in entries.flatten() {
            let dir = entry.path();
            let dirname = dir
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            if dirname.starts_with("llvm-") {
                let candidate = dir.join("bin").join(name);
                if candidate.exists() {
                    return Ok(candidate.to_string_lossy().into_owned());
                }
            }
        }
    }
    Err(format!(
        "missing tool '{}' (set {} or install it; hint: {})",
        name, env_var, hint
    ))
}

fn which_in_path(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if candidate
                    .metadata()
                    .map(|m| m.permissions().mode() & 0o111 != 0)
                    .unwrap_or(false)
                {
                    return Some(candidate);
                }
            }
            #[cfg(not(unix))]
            {
                return Some(candidate);
            }
        }
    }
    None
}

fn temp_dir() -> PathBuf {
    let n = TMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!("mita-build-{}-{}", std::process::id(), n))
}

/// Parses a source buffer into top-level expressions, converting parser panics
/// (the project's error convention) into `Result::Err`.
fn parse_source(content: &str) -> Result<Vec<Rc<Expr>>, String> {
    let result = std::panic::catch_unwind(|| {
        let mut parser = crate::Parser::new(content);
        let mut exprs = Vec::new();
        loop {
            match parser.skip_space() {
                '\n' => continue,
                '\0' => break,
                _ => {}
            }
            exprs.push(parser.list());
        }
        exprs
    });
    match result {
        Ok(exprs) => Ok(exprs),
        Err(payload) => {
            if let Some(err) = payload.downcast_ref::<crate::elementary::Error>() {
                Err(err.0.clone())
            } else if payload.downcast_ref::<crate::elementary::EOF>().is_some() {
                Err("unexpected end of input".to_string())
            } else if let Some(s) = payload.downcast_ref::<String>() {
                Err(s.clone())
            } else if let Some(s) = payload.downcast_ref::<&str>() {
                Err((*s).to_string())
            } else {
                Err("unknown parse error".to_string())
            }
        }
    }
}

fn run(cmd: &mut Command, what: &str) -> Result<(), String> {
    let output = cmd
        .output()
        .map_err(|e| format!("failed to run {}: {}", what, e))?;
    if !output.status.success() {
        return Err(format!(
            "{} failed:\n{}",
            what,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tempdir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mita-esp-idf-build-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(unix)]
    #[test]
    fn esp_idf_project_uses_resolved_config() {
        use std::os::unix::fs::PermissionsExt;

        if find_tool("MLIR_TRANSLATE", "mlir-translate", "install").is_err()
            || find_tool("LLC", "llc", "install").is_err()
        {
            return;
        }
        let dir = tempdir();
        let idf = dir.join("esp-idf");
        std::fs::create_dir_all(idf.join("tools")).unwrap();
        std::fs::write(idf.join("tools/idf.py"), "").unwrap();
        let fake = idf.join("fake-idf");
        std::fs::write(
            &fake,
            "#!/bin/sh\nprintf '%s|%s|%s\\n' \"$IDF_PATH\" \"$IDF_TOOLS_PATH\" \"$*\" > \"$IDF_PATH/invocation.log\"\nmkdir -p build\ntouch build/mita_app.bin\n",
        )
        .unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let config = IdfConfig {
            root: std::fs::canonicalize(&idf).unwrap(),
            tools: Some(dir.join("tools")),
            python_env: None,
            idf_py: fake,
            python: None,
        };
        let src = dir.join("prog.mita");
        std::fs::write(&src, "(beru (celi 1 2))").unwrap();
        let project = dir.join("project");
        let opts = BuildOptions {
            target: "esp32c3".into(),
            output: project.clone(),
            emit_mlir: None,
            emit_object: false,
            keep_temps: false,
        };
        build_esp_idf_project(
            &[src.display().to_string()],
            &opts,
            "riscv32-esp-elf",
            "+m,+c",
            "esp32c3",
            &config,
        )
        .unwrap();
        assert!(project.join("CMakeLists.txt").is_file());
        assert!(project.join("main/mita_app.o").is_file());
        assert!(project.join("main/mita_runtime.c").is_file());
        assert!(project.join("build/mita_app.bin").is_file());
        let log = std::fs::read_to_string(idf.join("invocation.log")).unwrap();
        assert!(log.contains("set-target esp32c3 build"), "{}", log);
        assert!(log.contains(&idf.display().to_string()), "{}", log);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
