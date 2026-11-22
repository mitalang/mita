//! Package manifest, registry install, and version resolution helpers.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Dependency {
    pub name: String,
    pub requirement: String,
}

#[derive(Debug, Clone, Default)]
pub struct Manifest {
    pub paths: Vec<String>,
    pub main: Option<String>,
    pub registry: Option<String>,
    pub dependencies: Vec<Dependency>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl Version {
    pub fn parse(text: &str) -> Result<Version, String> {
        let text = text.trim().trim_start_matches('v');
        let mut parts = text.split('.');
        let major = parts
            .next()
            .ok_or_else(|| format!("invalid version '{}'", text))?
            .parse::<u64>()
            .map_err(|_| format!("invalid version '{}'", text))?;
        let minor = match parts.next() {
            Some(value) if !value.is_empty() => value
                .parse::<u64>()
                .map_err(|_| format!("invalid version '{}'", text))?,
            _ => 0,
        };
        let patch = match parts.next() {
            Some(value) if !value.is_empty() => value
                .parse::<u64>()
                .map_err(|_| format!("invalid version '{}'", text))?,
            _ => 0,
        };
        if parts.next().is_some() {
            return Err(format!("invalid version '{}'", text));
        }
        Ok(Version {
            major,
            minor,
            patch,
        })
    }

    pub fn to_string(self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.major, self.minor, self.patch).cmp(&(other.major, other.minor, other.patch))
    }
}

pub fn parse_manifest(path: &Path) -> Result<Manifest, String> {
    let content = std::fs::read_to_string(path)
        .map_err(|err| format!("cannot read {}: {}", path.display(), err))?;
    let mut manifest = Manifest::default();
    for (line_no, raw) in content.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let key = parts.next().unwrap();
        let value = parts.next().ok_or_else(|| {
            format!(
                "{}:{}: '{}' needs a value",
                path.display(),
                line_no + 1,
                key
            )
        })?;
        match key {
            "path" => {
                if parts.next().is_some() {
                    return Err(format!(
                        "{}:{}: too many values",
                        path.display(),
                        line_no + 1
                    ));
                }
                manifest.paths.push(value.to_string());
            }
            "main" => manifest.main = Some(value.to_string()),
            "registry" => manifest.registry = Some(value.to_string()),
            "dep" => {
                let requirement = parts.next().ok_or_else(|| {
                    format!(
                        "{}:{}: 'dep {}' needs a version requirement",
                        path.display(),
                        line_no + 1,
                        value
                    )
                })?;
                if parts.next().is_some() {
                    return Err(format!(
                        "{}:{}: too many values",
                        path.display(),
                        line_no + 1
                    ));
                }
                manifest.dependencies.push(Dependency {
                    name: value.to_string(),
                    requirement: requirement.to_string(),
                });
            }
            other => {
                return Err(format!(
                    "{}:{}: unknown directive '{}'",
                    path.display(),
                    line_no + 1,
                    other
                ))
            }
        }
    }
    Ok(manifest)
}

pub fn version_matches(version: Version, requirement: &str) -> Result<bool, String> {
    let requirement = requirement.trim();
    if requirement.is_empty() || requirement == "*" {
        return Ok(true);
    }
    if let Some(rest) = requirement.strip_prefix(">=") {
        return Ok(version >= Version::parse(rest)?);
    }
    if let Some(rest) = requirement.strip_prefix("<=") {
        return Ok(version <= Version::parse(rest)?);
    }
    if let Some(rest) = requirement.strip_prefix('>') {
        return Ok(version > Version::parse(rest)?);
    }
    if let Some(rest) = requirement.strip_prefix('<') {
        return Ok(version < Version::parse(rest)?);
    }
    if let Some(rest) = requirement.strip_prefix('^') {
        let base = Version::parse(rest)?;
        if base.major > 0 {
            return Ok(version >= base
                && version
                    < Version {
                        major: base.major + 1,
                        minor: 0,
                        patch: 0,
                    });
        }
        if base.minor > 0 {
            return Ok(version >= base
                && version
                    < Version {
                        major: 0,
                        minor: base.minor + 1,
                        patch: 0,
                    });
        }
        return Ok(version >= base
            && version
                < Version {
                    major: 0,
                    minor: 0,
                    patch: base.patch + 1,
                });
    }
    if let Some(rest) = requirement.strip_prefix('~') {
        let base = Version::parse(rest)?;
        return Ok(version >= base
            && version
                < Version {
                    major: base.major,
                    minor: base.minor + 1,
                    patch: 0,
                });
    }
    if let Some(rest) = requirement.strip_prefix('=') {
        return Ok(version == Version::parse(rest)?);
    }
    Ok(version == Version::parse(requirement)?)
}

pub fn resolve_version(available: &[String], requirement: &str) -> Result<Version, String> {
    let mut matching = Vec::new();
    for text in available {
        let version = Version::parse(text)?;
        if version_matches(version, requirement)? {
            matching.push(version);
        }
    }
    matching
        .into_iter()
        .max()
        .ok_or_else(|| format!("no version satisfies '{}'", requirement))
}

pub fn registry_root(manifest: &Manifest, project_root: &Path) -> Result<PathBuf, String> {
    if let Some(registry) = &manifest.registry {
        return registry_path(registry, project_root);
    }
    if let Some(registry) = std::env::var_os("MITA_REGISTRY") {
        return registry_path(&registry.to_string_lossy(), project_root);
    }
    let home = std::env::var_os("HOME").ok_or_else(|| {
        "no registry configured: set MITA_REGISTRY or add 'registry <dir>'".to_string()
    })?;
    Ok(PathBuf::from(home).join(".mita").join("registry"))
}

fn registry_path(value: &str, project_root: &Path) -> Result<PathBuf, String> {
    if value.starts_with("http://")
        || value.starts_with("https://")
        || value.starts_with("file://")
    {
        return download_registry(value);
    }
    let path = PathBuf::from(value);
    Ok(if path.is_absolute() {
        path
    } else {
        project_root.join(path)
    })
}

fn cache_root() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".mita").join("cache");
    }
    std::env::temp_dir().join("mita-cache")
}

fn fnv1a(text: &str) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in text.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Downloads and extracts a registry tarball. The archive must contain package
/// directories at its top level (`<name>/<version>/...`).
fn download_registry(url: &str) -> Result<PathBuf, String> {
    let dir = cache_root().join(format!("{:016x}", fnv1a(url)));
    let root = dir.join("root");
    std::fs::create_dir_all(&dir)
        .map_err(|err| format!("cannot create {}: {}", dir.display(), err))?;
    let archive = dir.join("registry.tar.gz");
    let status = std::process::Command::new("curl")
        .args(["-fsSL", "-o"])
        .arg(&archive)
        .arg(url)
        .status()
        .map_err(|err| format!("cannot run curl: {}", err))?;
    if !status.success() {
        return Err(format!("failed to download registry {}", url));
    }
    if root.exists() {
        std::fs::remove_dir_all(&root)
            .map_err(|err| format!("cannot clear {}: {}", root.display(), err))?;
    }
    std::fs::create_dir_all(&root)
        .map_err(|err| format!("cannot create {}: {}", root.display(), err))?;
    let status = std::process::Command::new("tar")
        .args(["-xzf"])
        .arg(&archive)
        .arg("-C")
        .arg(&root)
        .status()
        .map_err(|err| format!("cannot run tar: {}", err))?;
    if !status.success() {
        return Err(format!("failed to extract registry {}", url));
    }
    Ok(root)
}

pub fn installed_root(project_root: &Path) -> PathBuf {
    project_root.join(".mita").join("packages")
}

pub fn lock_path(project_root: &Path) -> PathBuf {
    project_root.join("mita.lock")
}

pub fn read_lock(path: &Path) -> Result<Vec<(String, Version)>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let content = std::fs::read_to_string(path)
        .map_err(|err| format!("cannot read {}: {}", path.display(), err))?;
    let mut entries = Vec::new();
    for (line_no, raw) in content.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let name = parts.next().unwrap();
        let version = parts.next().ok_or_else(|| {
            format!("{}:{}: expected '<name> <version>'", path.display(), line_no + 1)
        })?;
        if parts.next().is_some() {
            return Err(format!("{}:{}: too many values", path.display(), line_no + 1));
        }
        entries.push((name.to_string(), Version::parse(version)?));
    }
    Ok(entries)
}

pub fn write_lock(path: &Path, entries: &[(String, Version)]) -> Result<(), String> {
    let mut out = String::from("# mita.lock - generated by `mita pkg install`\n");
    for (name, version) in entries {
        out.push_str(&format!("{} {}\n", name, version.to_string()));
    }
    std::fs::write(path, out).map_err(|err| format!("cannot write {}: {}", path.display(), err))
}

#[derive(Debug, Clone)]
pub struct Installed {
    pub name: String,
    pub version: Version,
    pub directory: PathBuf,
}

pub fn install(project_root: &Path, manifest: &Manifest) -> Result<Vec<Installed>, String> {
    let registry = registry_root(manifest, project_root)?;
    if !registry.is_dir() {
        return Err(format!(
            "registry directory not found: {}",
            registry.display()
        ));
    }
    let installed_root = installed_root(project_root);
    std::fs::create_dir_all(&installed_root)
        .map_err(|err| format!("cannot create {}: {}", installed_root.display(), err))?;
    let mut installed = Vec::new();
    for dep in &manifest.dependencies {
        let package_registry = registry.join(&dep.name);
        if !package_registry.is_dir() {
            return Err(format!(
                "package '{}' not found in {}",
                dep.name,
                registry.display()
            ));
        }
        let mut available = Vec::new();
        let entries = std::fs::read_dir(&package_registry)
            .map_err(|err| format!("cannot read {}: {}", package_registry.display(), err))?;
        for entry in entries.flatten() {
            if !entry.path().is_dir() {
                continue;
            }
            if let Some(name) = entry.file_name().to_str() {
                if Version::parse(name).is_ok() {
                    available.push(name.to_string());
                }
            }
        }
        available.sort();
        let version = resolve_version(&available, &dep.requirement)
            .map_err(|err| format!("{}: {}", dep.name, err))?;
        let source = package_registry.join(version.to_string());
        let target = installed_root.join(&dep.name).join(version.to_string());
        if !target.exists() {
            copy_dir(&source, &target)?;
        }
        installed.push(Installed {
            name: dep.name.clone(),
            version,
            directory: target,
        });
    }
    installed.sort_by(|a, b| a.name.cmp(&b.name));
    write_lock(
        &lock_path(project_root),
        &installed
            .iter()
            .map(|item| (item.name.clone(), item.version))
            .collect::<Vec<_>>(),
    )?;
    Ok(installed)
}

fn copy_dir(source: &Path, target: &Path) -> Result<(), String> {
    std::fs::create_dir_all(target)
        .map_err(|err| format!("cannot create {}: {}", target.display(), err))?;
    for entry in std::fs::read_dir(source)
        .map_err(|err| format!("cannot read {}: {}", source.display(), err))?
    {
        let entry = entry.map_err(|err| format!("cannot read {}: {}", source.display(), err))?;
        let file_type = entry
            .file_type()
            .map_err(|err| format!("cannot stat {}: {}", entry.path().display(), err))?;
        let destination = target.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir(&entry.path(), &destination)?;
        } else if file_type.is_file() {
            std::fs::copy(entry.path(), &destination).map_err(|err| {
                format!(
                    "cannot copy {} to {}: {}",
                    entry.path().display(),
                    destination.display(),
                    err
                )
            })?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_parse_and_compare() {
        assert_eq!(Version::parse("1.2.3").unwrap().to_string(), "1.2.3");
        assert_eq!(Version::parse("v2").unwrap().to_string(), "2.0.0");
        assert!(Version::parse("1.2.3.4").is_err());
        assert!(Version::parse("x.y.z").is_err());
    }

    #[test]
    fn requirements_match_expected_ranges() {
        let versions = vec![
            "0.1.0".to_string(),
            "0.1.2".to_string(),
            "0.2.0".to_string(),
            "1.0.0".to_string(),
            "1.2.0".to_string(),
            "1.2.5".to_string(),
            "2.0.0".to_string(),
        ];
        assert_eq!(
            resolve_version(&versions, "^1.0.0").unwrap(),
            Version::parse("1.2.5").unwrap()
        );
        assert_eq!(
            resolve_version(&versions, "~1.2.0").unwrap(),
            Version::parse("1.2.5").unwrap()
        );
        assert_eq!(
            resolve_version(&versions, "0.1.0").unwrap(),
            Version::parse("0.1.0").unwrap()
        );
        assert_eq!(
            resolve_version(&versions, ">=1.0.0").unwrap(),
            Version::parse("2.0.0").unwrap()
        );
        assert!(resolve_version(&versions, "^3.0.0").is_err());
        assert!(version_matches(Version::parse("2.0.0").unwrap(), "^1.0.0").unwrap() == false);
    }
}
