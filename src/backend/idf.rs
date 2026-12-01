//! ESP-IDF discovery for the ESP32-family targets.
//!
//! No installation path is hard-coded. The standard ESP-IDF environment wins,
//! with `MITA_*` overrides for repositories/toolchains installed elsewhere:
//!
//! - `MITA_IDF_PATH` then `IDF_PATH` for the ESP-IDF checkout
//! - `MITA_IDF_TOOLS_PATH` then `IDF_TOOLS_PATH` for the tools directory
//! - `IDF_PYTHON_ENV_PATH` for the Python environment created by `install.sh`
//! - `MITA_IDF_PY` for an `idf.py` wrapper, otherwise `<IDF_PATH>/tools/idf.py`
//! - `MITA_IDF_PYTHON` for the Python interpreter used to launch `idf.py`
//!
//! The MITA build pipeline only needs these values when it produces an
//! ESP-IDF firmware project; relocatable object output (`--emit-object`) is
//! toolchain-independent.

use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdfConfig {
    pub root: PathBuf,
    pub tools: Option<PathBuf>,
    pub python_env: Option<PathBuf>,
    pub idf_py: PathBuf,
    pub python: Option<PathBuf>,
}

impl IdfConfig {
    /// Resolves paths from the process environment.
    pub fn discover() -> Result<Self, String> {
        Self::resolve(
            std::env::var_os("MITA_IDF_PATH").map(PathBuf::from),
            std::env::var_os("IDF_PATH").map(PathBuf::from),
            std::env::var_os("MITA_IDF_TOOLS_PATH")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("IDF_TOOLS_PATH").map(PathBuf::from)),
            std::env::var_os("IDF_PYTHON_ENV_PATH").map(PathBuf::from),
            std::env::var_os("MITA_IDF_PY").map(PathBuf::from),
            std::env::var_os("MITA_IDF_PYTHON").map(PathBuf::from),
        )
    }

    /// Pure resolver used by `discover` and tests.
    pub fn resolve(
        mita_path: Option<PathBuf>,
        idf_path: Option<PathBuf>,
        tools: Option<PathBuf>,
        python_env: Option<PathBuf>,
        idf_py_override: Option<PathBuf>,
        python: Option<PathBuf>,
    ) -> Result<Self, String> {
        let root = mita_path
            .or(idf_path)
            .ok_or_else(|| {
                "ESP-IDF not found: set IDF_PATH (or MITA_IDF_PATH) to the ESP-IDF checkout"
                    .to_string()
            })?;
        let root = std::fs::canonicalize(&root).map_err(|err| {
            format!(
                "ESP-IDF path '{}' cannot be opened: {}",
                root.display(),
                err
            )
        })?;
        if !root.join("tools").is_dir() {
            return Err(format!(
                "ESP-IDF path '{}' does not contain a tools/ directory",
                root.display()
            ));
        }
        let idf_py = idf_py_override.unwrap_or_else(|| root.join("tools").join("idf.py"));
        if !idf_py.is_file() {
            return Err(format!(
                "idf.py not found at '{}'; set MITA_IDF_PY or point IDF_PATH at a full ESP-IDF checkout",
                idf_py.display()
            ));
        }
        Ok(IdfConfig {
            root,
            tools,
            python_env,
            idf_py,
            python,
        })
    }

    /// Builds a command for `idf.py`, exporting the resolved ESP-IDF paths.
    pub fn idf_command(&self) -> Command {
        let use_python = self.python.is_some()
            || self
                .idf_py
                .extension()
                .and_then(|extension| extension.to_str())
                .map(|extension| extension.eq_ignore_ascii_case("py"))
                .unwrap_or(false);
        let mut command = if use_python {
            let python = self
                .python
                .clone()
                .unwrap_or_else(|| PathBuf::from("python"));
            let mut command = Command::new(python);
            command.arg(&self.idf_py);
            command
        } else {
            Command::new(&self.idf_py)
        };
        command.env("IDF_PATH", &self.root);
        if let Some(tools) = &self.tools {
            command.env("IDF_TOOLS_PATH", tools);
        }
        if let Some(python_env) = &self.python_env {
            command.env("IDF_PYTHON_ENV_PATH", python_env);
        }
        command
    }

    /// The chip name understood by `idf.py set-target`.
    pub fn chip_target(chip: &str) -> Option<&'static str> {
        match chip {
            "esp32" => Some("esp32"),
            "esp32s2" => Some("esp32s2"),
            "esp32s3" => Some("esp32s3"),
            "esp32c2" => Some("esp32c2"),
            "esp32c3" => Some("esp32c3"),
            "esp32c5" => Some("esp32c5"),
            "esp32c6" => Some("esp32c6"),
            "esp32c61" => Some("esp32c61"),
            "esp32h2" => Some("esp32h2"),
            "esp32h4" => Some("esp32h4"),
            "esp32h21" => Some("esp32h21"),
            "esp32p4" => Some("esp32p4"),
            _ => None,
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}

#[cfg(test)]
mod tests {
    use super::IdfConfig;
    use std::path::PathBuf;

    fn fake_idf() -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "mita-idf-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let root = dir.join("esp-idf");
        std::fs::create_dir_all(root.join("tools")).unwrap();
        std::fs::write(root.join("tools/idf.py"), "#!/usr/bin/env python3\n").unwrap();
        (dir, root)
    }

    #[test]
    fn mita_path_overrides_idf_path() {
        let (dir, root) = fake_idf();
        let other = dir.join("other");
        std::fs::create_dir_all(other.join("tools")).unwrap();
        std::fs::write(other.join("tools/idf.py"), "").unwrap();
        let config = IdfConfig::resolve(
            Some(root.clone()),
            Some(other),
            None,
            None,
            None,
            None,
        )
        .unwrap();
        assert_eq!(config.root, std::fs::canonicalize(&root).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_idf_path_is_reported() {
        let err = IdfConfig::resolve(None, None, None, None, None, None).unwrap_err();
        assert!(err.contains("IDF_PATH"), "{}", err);
    }

    #[test]
    fn missing_idf_py_is_reported() {
        let (dir, root) = fake_idf();
        std::fs::remove_file(root.join("tools/idf.py")).unwrap();
        let err = IdfConfig::resolve(None, Some(root), None, None, None, None).unwrap_err();
        assert!(err.contains("idf.py"), "{}", err);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
