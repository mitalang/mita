//! Package manifests, registry metadata, dependency resolution, and locking.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::expr::Expr;
use crate::parser::Parser;
use crate::token::TokenType;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DependencySource {
    Registry,
    Path(PathBuf),
}

#[derive(Debug, Clone)]
pub struct Dependency {
    pub name: String,
    pub requirement: Option<String>,
    pub source: DependencySource,
}

#[derive(Debug, Clone, Default)]
pub struct Manifest {
    pub name: Option<String>,
    pub version: Option<String>,
    pub paths: Vec<String>,
    pub main: Option<String>,
    pub registry: Option<String>,
    pub dependencies: Vec<Dependency>,
    pub dev_dependencies: Vec<Dependency>,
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

fn parse_forms(source: &str) -> Vec<std::rc::Rc<Expr>> {
    let mut parser = Parser::new(source);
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
}

fn proper_list(expr: &Expr) -> Option<Vec<std::rc::Rc<Expr>>> {
    let mut items = Vec::new();
    let mut current = expr;
    loop {
        match current {
            Expr::Nil => return Some(items),
            Expr::Cons { lawa, kucha } => {
                items.push(lawa.clone());
                current = kucha;
            }
            _ => return None,
        }
    }
}

fn form_head(form: &Expr) -> Option<String> {
    form.lawa().get_atom().map(|token| token.text.clone())
}

fn string_value(expr: &Expr, what: &str) -> Result<String, String> {
    let token = expr
        .get_atom()
        .ok_or_else(|| format!("{} must be a string", what))?;
    if token.typ != TokenType::String && token.typ != TokenType::Tiga {
        return Err(format!("{} must be a string", what));
    }
    Ok(token.text.clone())
}

fn parse_dependency(form: &Expr) -> Result<Dependency, String> {
    let parts = proper_list(form).ok_or_else(|| "dep must be a proper list".to_string())?;
    if parts.len() < 2 || form_head(form).as_deref() != Some("dep") {
        return Err("expected (dep \"name\" \"requirement\") or (dep \"name\" (path \"...\"))".to_string());
    }
    let name = string_value(&parts[1], "dependency name")?;
    if parts.len() == 2 {
        return Err(format!("dependency '{}' needs a version or path", name));
    }
    if parts.len() > 3 {
        return Err(format!("dependency '{}' has too many fields", name));
    }
    let spec = &parts[2];
    if let Some(head) = form_head(spec) {
        if head == "path" {
            let fields = proper_list(spec).ok_or_else(|| "path dependency must be a list".to_string())?;
            if fields.len() != 2 {
                return Err(format!("path dependency '{}' expects one path", name));
            }
            return Ok(Dependency {
                name,
                requirement: None,
                source: DependencySource::Path(PathBuf::from(string_value(&fields[1], "dependency path")?)),
            });
        }
    }
    Ok(Dependency {
        name,
        requirement: Some(string_value(spec, "dependency requirement")?),
        source: DependencySource::Registry,
    })
}

fn parse_dependency_list(form: &Expr, field: &str) -> Result<Vec<Dependency>, String> {
    let parts = proper_list(form).ok_or_else(|| format!("{} must be a list", field))?;
    let mut deps = Vec::new();
    for item in parts.iter().skip(1) {
        deps.push(parse_dependency(item)?);
    }
    Ok(deps)
}

fn parse_manifest_sexpr(source: &str) -> Result<Manifest, String> {
    let forms = parse_forms(source);
    let root = forms
        .first()
        .ok_or_else(|| "mita.pkg is empty".to_string())?;
    let parts = proper_list(root).ok_or_else(|| "mita.pkg must contain a proper form".to_string())?;
    if parts.is_empty() || form_head(root).as_deref() != Some("mita-package") {
        return Err("mita.pkg v2 must start with (mita-package ...)".to_string());
    }
    let mut manifest = Manifest::default();
    for form in parts.iter().skip(1) {
        let head = form_head(form).unwrap_or_default();
        match head.as_str() {
            "name" => {
                let fields = proper_list(form).ok_or_else(|| "name must be a list".to_string())?;
                if fields.len() != 2 {
                    return Err("name expects one value".to_string());
                }
                manifest.name = Some(string_value(&fields[1], "name")?);
            }
            "version" => {
                let fields = proper_list(form).ok_or_else(|| "version must be a list".to_string())?;
                if fields.len() != 2 {
                    return Err("version expects one value".to_string());
                }
                manifest.version = Some(string_value(&fields[1], "version")?);
            }
            "main" => {
                let fields = proper_list(form).ok_or_else(|| "main must be a list".to_string())?;
                if fields.len() != 2 {
                    return Err("main expects one value".to_string());
                }
                manifest.main = Some(string_value(&fields[1], "main")?);
            }
            "path" | "paths" => {
                let fields = proper_list(form).ok_or_else(|| "path must be a list".to_string())?;
                if fields.len() != 2 {
                    return Err("path expects one value".to_string());
                }
                manifest.paths.push(string_value(&fields[1], "path")?);
            }
            "registry" => {
                let fields = proper_list(form).ok_or_else(|| "registry must be a list".to_string())?;
                if fields.len() != 2 {
                    return Err("registry expects one value".to_string());
                }
                manifest.registry = Some(string_value(&fields[1], "registry")?);
            }
            "dependencies" => manifest.dependencies = parse_dependency_list(form, "dependencies")?,
            "dev-dependencies" => {
                manifest.dev_dependencies = parse_dependency_list(form, "dev-dependencies")?
            }
            other => return Err(format!("unknown mita.pkg field '{}'", other)),
        }
    }
    Ok(manifest)
}

pub fn parse_manifest(path: &Path) -> Result<Manifest, String> {
    let content = std::fs::read_to_string(path)
        .map_err(|err| format!("cannot read {}: {}", path.display(), err))?;
    let is_v2 = content
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with(';'))
        .map(|line| line.starts_with('('))
        .unwrap_or(false);
    if is_v2 {
        return parse_manifest_sexpr(&content)
            .map_err(|err| format!("{}: {}", path.display(), err));
    }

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
                    requirement: Some(requirement.to_string()),
                    source: DependencySource::Registry,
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

fn resolve_versions(available: &[String], requirements: &[String]) -> Result<Version, String> {
    let mut matching = Vec::new();
    for text in available {
        let version = Version::parse(text)?;
        let mut ok = true;
        for requirement in requirements {
            if !version_matches(version, requirement)? {
                ok = false;
                break;
            }
        }
        if ok {
            matching.push(version);
        }
    }
    matching
        .into_iter()
        .max()
        .ok_or_else(|| format!("no version satisfies {}", requirements.join(", ")))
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

/// Downloads and extracts a registry tarball. The archive must contain
/// `index/` and `packages/` at its top level.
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

#[derive(Debug, Clone)]
struct Release {
    version: Version,
    checksum: Option<String>,
    dependencies: Vec<Dependency>,
}

fn parse_release(form: &Expr) -> Result<Release, String> {
    if form_head(form).as_deref() != Some("release") {
        return Err("expected (release ...)".to_string());
    }
    let parts = proper_list(form).ok_or_else(|| "release must be a proper list".to_string())?;
    let mut version = None;
    let mut checksum = None;
    let mut dependencies = Vec::new();
    for item in parts.iter().skip(1) {
        match form_head(item).as_deref() {
            Some("version") => {
                let fields = proper_list(item).ok_or_else(|| "version must be a list".to_string())?;
                if fields.len() != 2 {
                    return Err("release version expects one value".to_string());
                }
                version = Some(Version::parse(&string_value(&fields[1], "version")?)?);
            }
            Some("checksum") => {
                let fields = proper_list(item).ok_or_else(|| "checksum must be a list".to_string())?;
                if fields.len() != 2 {
                    return Err("release checksum expects one value".to_string());
                }
                checksum = Some(string_value(&fields[1], "checksum")?);
            }
            Some("dependencies") => dependencies = parse_dependency_list(item, "dependencies")?,
            Some(other) => return Err(format!("unknown release field '{}'", other)),
            None => return Err("invalid release field".to_string()),
        }
    }
    Ok(Release {
        version: version.ok_or_else(|| "release is missing version".to_string())?,
        checksum,
        dependencies,
    })
}

fn read_releases(registry: &Path, name: &str) -> Result<Vec<Release>, String> {
    let path = registry.join("index").join(name);
    if !path.is_file() {
        return Err(format!("package '{}' not found in {}", name, registry.display()));
    }
    let source = std::fs::read_to_string(&path)
        .map_err(|err| format!("cannot read {}: {}", path.display(), err))?;
    let mut releases = Vec::new();
    for form in parse_forms(&source) {
        releases.push(parse_release(&form).map_err(|err| format!("{}: {}", path.display(), err))?);
    }
    if releases.is_empty() {
        return Err(format!("package '{}' has no releases", name));
    }
    Ok(releases)
}


fn package_dir(registry: &Path, name: &str, version: Version) -> PathBuf {
    registry
        .join("packages")
        .join(name)
        .join(version.to_string())
}

fn checksum_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{:02x}", byte));
    }
    out
}

/// SHA-256 over a deterministic walk of a package directory.
pub fn checksum_dir(path: &Path) -> Result<String, String> {
    fn collect(root: &Path, dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
        let entries = std::fs::read_dir(dir)
            .map_err(|err| format!("cannot read {}: {}", dir.display(), err))?;
        for entry in entries {
            let entry = entry.map_err(|err| format!("cannot read {}: {}", dir.display(), err))?;
            let path = entry.path();
            if path.is_dir() {
                collect(root, &path, files)?;
            } else if path.is_file() {
                files.push(path.strip_prefix(root).unwrap_or(&path).to_path_buf());
            }
        }
        Ok(())
    }

    let mut files = Vec::new();
    collect(path, path, &mut files)?;
    files.sort();
    let mut hasher = Sha256::new();
    for relative in files {
        let full = path.join(&relative);
        let data = std::fs::read(&full)
            .map_err(|err| format!("cannot read {}: {}", full.display(), err))?;
        hasher.update(relative.to_string_lossy().as_bytes());
        hasher.update([0]);
        hasher.update((data.len() as u64).to_le_bytes());
        hasher.update(&data);
    }
    Ok(format!("sha256:{}", checksum_hex(&hasher.finalize())))
}

fn verify_package(path: &Path, expected: Option<&str>) -> Result<String, String> {
    let actual = checksum_dir(path)?;
    if let Some(expected) = expected {
        if expected != actual {
            return Err(format!(
                "checksum mismatch for {}: expected {}, got {}",
                path.display(),
                expected,
                actual
            ));
        }
    }
    Ok(actual)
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

pub fn installed_root(project_root: &Path) -> PathBuf {
    project_root.join(".mita").join("packages")
}

pub fn lock_path(project_root: &Path) -> PathBuf {
    project_root.join("mita.lock")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockSource {
    Registry(String),
    Path(PathBuf),
}

impl LockSource {
    fn encode(&self) -> String {
        match self {
            LockSource::Registry(path) => format!("registry+{}", path),
            LockSource::Path(path) => format!("path+{}", path.display()),
        }
    }

    fn decode(value: &str) -> LockSource {
        if let Some(path) = value.strip_prefix("path+") {
            LockSource::Path(PathBuf::from(path))
        } else if let Some(path) = value.strip_prefix("registry+") {
            LockSource::Registry(path.to_string())
        } else {
            LockSource::Registry(value.to_string())
        }
    }
}

#[derive(Debug, Clone)]
pub struct LockedPackage {
    pub name: String,
    pub version: Option<Version>,
    pub source: LockSource,
    pub checksum: Option<String>,
    pub dependencies: Vec<String>,
}

pub fn read_lock(path: &Path) -> Result<Vec<LockedPackage>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let content = std::fs::read_to_string(path)
        .map_err(|err| format!("cannot read {}: {}", path.display(), err))?;
    let first = content
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with(';'))
        .unwrap_or("");
    if first.starts_with('(') {
        return read_lock_sexpr(path, &content);
    }

    // Legacy v1 lock: `<name> <version>`.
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
        entries.push(LockedPackage {
            name: name.to_string(),
            version: Some(Version::parse(version)?),
            source: LockSource::Registry(String::new()),
            checksum: None,
            dependencies: Vec::new(),
        });
    }
    Ok(entries)
}

fn read_lock_sexpr(path: &Path, content: &str) -> Result<Vec<LockedPackage>, String> {
    let forms = parse_forms(content);
    let root = forms
        .first()
        .ok_or_else(|| format!("{}: empty lockfile", path.display()))?;
    if form_head(root).as_deref() != Some("mita-lock") {
        return Err(format!("{}: expected (mita-lock ...)", path.display()));
    }
    let parts = proper_list(root)
        .ok_or_else(|| format!("{}: lock must be a proper form", path.display()))?;
    let mut packages = Vec::new();
    for form in parts.iter().skip(1) {
        if form_head(form).as_deref() == Some("version") {
            continue;
        }
        if form_head(form).as_deref() != Some("package") {
            return Err(format!("{}: unknown lock field", path.display()));
        }
        let fields = proper_list(form)
            .ok_or_else(|| format!("{}: package must be a list", path.display()))?;
        let mut name = None;
        let mut version = None;
        let mut source = None;
        let mut checksum = None;
        let mut dependencies = Vec::new();
        for field in fields.iter().skip(1) {
            match form_head(field).as_deref() {
                Some("name") => {
                    let values = proper_list(field).ok_or_else(|| "lock name must be a list".to_string())?;
                    if values.len() != 2 {
                        return Err("lock name expects one value".to_string());
                    }
                    name = Some(string_value(&values[1], "lock name")?);
                }
                Some("version") => {
                    let values =
                        proper_list(field).ok_or_else(|| "lock version must be a list".to_string())?;
                    if values.len() != 2 {
                        return Err("lock version expects one value".to_string());
                    }
                    version = Some(Version::parse(&string_value(&values[1], "lock version")?)?);
                }
                Some("source") => {
                    let values =
                        proper_list(field).ok_or_else(|| "lock source must be a list".to_string())?;
                    if values.len() != 2 {
                        return Err("lock source expects one value".to_string());
                    }
                    source = Some(LockSource::decode(&string_value(&values[1], "lock source")?));
                }
                Some("checksum") => {
                    let values =
                        proper_list(field).ok_or_else(|| "lock checksum must be a list".to_string())?;
                    if values.len() != 2 {
                        return Err("lock checksum expects one value".to_string());
                    }
                    checksum = Some(string_value(&values[1], "lock checksum")?);
                }
                Some("dependencies") => {
                    let values = proper_list(field)
                        .ok_or_else(|| "lock dependencies must be a list".to_string())?;
                    for value in values.iter().skip(1) {
                        dependencies.push(string_value(value, "lock dependency")?);
                    }
                }
                Some(other) => return Err(format!("unknown lock field '{}'", other)),
                None => return Err("invalid lock field".to_string()),
            }
        }
        packages.push(LockedPackage {
            name: name.ok_or_else(|| "lock package is missing name".to_string())?,
            version,
            source: source.ok_or_else(|| "lock package is missing source".to_string())?,
            checksum,
            dependencies,
        });
    }
    Ok(packages)
}

pub fn write_lock(path: &Path, entries: &[LockedPackage]) -> Result<(), String> {
    let mut out = String::from("; mita.lock - generated by `mita tiga tomo`\n(mita-lock\n  (version 1)\n");
    for entry in entries {
        out.push_str("  (package\n");
        out.push_str(&format!("    (name \"{}\")\n", entry.name));
        if let Some(version) = entry.version {
            out.push_str(&format!("    (version \"{}\")\n", version.to_string()));
        }
        out.push_str(&format!("    (source \"{}\")\n", entry.source.encode()));
        if let Some(checksum) = &entry.checksum {
            out.push_str(&format!("    (checksum \"{}\")\n", checksum));
        }
        if !entry.dependencies.is_empty() {
            out.push_str("    (dependencies\n");
            for dependency in &entry.dependencies {
                out.push_str(&format!("      \"{}\"\n", dependency));
            }
            out.push_str("    )\n");
        }
        out.push_str("  )\n");
    }
    out.push_str(")\n");
    std::fs::write(path, out).map_err(|err| format!("cannot write {}: {}", path.display(), err))
}

#[derive(Debug, Clone)]
pub struct Installed {
    pub name: String,
    pub version: Option<Version>,
    pub source: LockSource,
    pub directory: PathBuf,
    pub checksum: Option<String>,
    pub dependencies: Vec<String>,
}

#[derive(Debug, Clone)]
struct Resolved {
    name: String,
    version: Option<Version>,
    source: LockSource,
    source_dir: PathBuf,
    checksum: Option<String>,
    dependencies: Vec<String>,
}

fn resolve_manifest_path(project_root: &Path, dep: &Dependency) -> Result<PathBuf, String> {
    let path = match &dep.source {
        DependencySource::Path(path) => {
            if path.is_absolute() {
                path.clone()
            } else {
                project_root.join(path)
            }
        }
        DependencySource::Registry => unreachable!(),
    };
    std::fs::canonicalize(&path)
        .map_err(|err| format!("cannot open path dependency {}: {}", path.display(), err))
}

fn resolve_dependencies(
    project_root: &Path,
    manifest: &Manifest,
    registry: &Path,
    locked: &HashMap<String, Version>,
) -> Result<Vec<Resolved>, String> {
    let mut constraints: HashMap<String, Vec<String>> = HashMap::new();
    let mut selected: BTreeMap<String, Release> = BTreeMap::new();
    let mut paths: BTreeMap<String, (Option<Version>, PathBuf)> = BTreeMap::new();
    let mut seen_paths = HashSet::new();
    let mut processed = HashSet::new();
    let mut queue: VecDeque<Dependency> = manifest.dependencies.iter().cloned().collect();

    while let Some(dep) = queue.pop_front() {
        match &dep.source {
            DependencySource::Path(_) => {
                let path = resolve_manifest_path(project_root, &dep)?;
                if !seen_paths.insert(path.clone()) {
                    continue;
                }
                let package = parse_manifest(&path.join("mita.pkg"))?;
                let name = package.name.clone().unwrap_or_else(|| dep.name.clone());
                let version = package
                    .version
                    .as_deref()
                    .map(Version::parse)
                    .transpose()?;
                paths.insert(name, (version, path));
                for nested in package.dependencies {
                    queue.push_back(nested);
                }
            }
            DependencySource::Registry => {
                let requirement = dep.requirement.clone().unwrap_or_else(|| "*".to_string());
                let entry = constraints.entry(dep.name.clone()).or_default();
                if !entry.contains(&requirement) {
                    entry.push(requirement);
                }
                let releases = read_releases(registry, &dep.name)?;
                let versions: Vec<String> = releases
                    .iter()
                    .map(|release| release.version.to_string())
                    .collect();
                let version = locked
                    .get(&dep.name)
                    .copied()
                    .filter(|version| {
                        constraints[&dep.name]
                            .iter()
                            .all(|requirement| version_matches(*version, requirement).unwrap_or(false))
                    })
                    .filter(|version| releases.iter().any(|release| release.version == *version))
                    .unwrap_or(resolve_versions(&versions, &constraints[&dep.name])?);
                let release = releases
                    .into_iter()
                    .find(|release| release.version == version)
                    .expect("resolved release must exist");
                let key = format!("{} {}", dep.name, version.to_string());
                if processed.insert(key) {
                    for nested in release.dependencies.clone() {
                        queue.push_back(nested);
                    }
                    selected.insert(dep.name.clone(), release);
                }
            }
        }
    }

    let mut resolved = Vec::new();
    for (name, release) in selected {
        let dir = package_dir(registry, &name, release.version);
        let checksum = verify_package(&dir, release.checksum.as_deref())?;
        resolved.push(Resolved {
            name,
            version: Some(release.version),
            source: LockSource::Registry(registry.display().to_string()),
            source_dir: dir,
            checksum: Some(checksum),
            dependencies: release
                .dependencies
                .into_iter()
                .map(|dependency| dependency.name)
                .collect(),
        });
    }
    for (name, (version, path)) in paths {
        resolved.push(Resolved {
            name,
            version,
            source: LockSource::Path(path.clone()),
            source_dir: path,
            checksum: None,
            dependencies: Vec::new(),
        });
    }
    resolved.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(resolved)
}


pub struct Published {
    pub name: String,
    pub version: Version,
    pub directory: PathBuf,
    pub checksum: String,
}

/// Searches registry package names for `query`, returning sorted versions.
pub fn search(
    manifest: &Manifest,
    project_root: &Path,
    query: &str,
) -> Result<Vec<(String, Vec<String>)>, String> {
    let registry = registry_root(manifest, project_root)?;
    let index = registry.join("index");
    let entries = std::fs::read_dir(&index)
        .map_err(|err| format!("cannot read registry index {}: {}", index.display(), err))?;
    let needle = query.to_lowercase();
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|err| format!("cannot read {}: {}", index.display(), err))?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.to_lowercase().contains(&needle) {
            continue;
        }
        let releases = read_releases(&registry, &name)?;
        let mut versions: Vec<String> = releases
            .iter()
            .map(|release| release.version.to_string())
            .collect();
        versions.sort();
        found.push((name, versions));
    }
    found.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(found)
}

fn copy_publish_tree(source: &Path, target: &Path, registry: &Path) -> Result<(), String> {
    std::fs::create_dir_all(target)
        .map_err(|err| format!("cannot create {}: {}", target.display(), err))?;
    let registry = registry
        .canonicalize()
        .unwrap_or_else(|_| registry.to_path_buf());
    for entry in std::fs::read_dir(source)
        .map_err(|err| format!("cannot read {}: {}", source.display(), err))?
    {
        let entry = entry.map_err(|err| format!("cannot read {}: {}", source.display(), err))?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if matches!(name.as_str(), ".git" | ".mita" | "target" | "mita.lock") {
            continue;
        }
        let canonical = path.canonicalize().unwrap_or_else(|_| path.clone());
        if canonical == registry || canonical.starts_with(&registry) {
            continue;
        }
        let destination = target.join(entry.file_name());
        let file_type = entry
            .file_type()
            .map_err(|err| format!("cannot stat {}: {}", path.display(), err))?;
        if file_type.is_dir() {
            copy_publish_tree(&path, &destination, &registry)?;
        } else if file_type.is_file() {
            std::fs::copy(&path, &destination).map_err(|err| {
                format!(
                    "cannot copy {} to {}: {}",
                    path.display(),
                    destination.display(),
                    err
                )
            })?;
        }
    }
    Ok(())
}

/// Publishes the current project into a local registry (index + packages).
pub fn publish(project_root: &Path, manifest: &Manifest) -> Result<Published, String> {
    if let Some(registry) = &manifest.registry {
        if registry.starts_with("http://")
            || registry.starts_with("https://")
            || registry.starts_with("file://")
        {
            return Err("publish requires a local registry path".to_string());
        }
    }
    let name = manifest
        .name
        .clone()
        .ok_or_else(|| "manifest is missing a package name".to_string())?;
    let version = Version::parse(
        manifest
            .version
            .as_deref()
            .ok_or_else(|| "manifest is missing a package version".to_string())?,
    )?;
    for dependency in manifest.dependencies.iter().chain(manifest.dev_dependencies.iter()) {
        if matches!(dependency.source, DependencySource::Path(_)) {
            return Err(format!(
                "cannot publish path dependency '{}'; use a registry dependency",
                dependency.name
            ));
        }
    }
    let registry = registry_root(manifest, project_root)?;
    let target = package_dir(&registry, &name, version);
    if target.exists() {
        return Err(format!(
            "{} {} is already published at {}",
            name,
            version.to_string(),
            target.display()
        ));
    }
    copy_publish_tree(project_root, &target, &registry)?;
    let checksum = checksum_dir(&target)?;
    let mut dependencies = String::new();
    if !manifest.dependencies.is_empty() {
        let entries: Vec<String> = manifest
            .dependencies
            .iter()
            .map(|dependency| {
                let requirement = dependency.requirement.clone().unwrap_or_default();
                format!(
                    "(dep \"{}\" \"{}\")",
                    dependency.name.replace('"', "\\\""),
                    requirement.replace('"', "\\\"")
                )
            })
            .collect();
        dependencies = format!(" (dependencies {})", entries.join(" "));
    }
    let index = registry.join("index").join(&name);
    if let Some(parent) = index.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("cannot create {}: {}", parent.display(), err))?;
    }
    let mut text = std::fs::read_to_string(&index).unwrap_or_default();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&format!(
        "(release (version \"{}\") (checksum \"{}\"){})\n",
        version.to_string(), checksum, dependencies
    ));
    std::fs::write(&index, text)
        .map_err(|err| format!("cannot write {}: {}", index.display(), err))?;
    Ok(Published {
        name,
        version,
        directory: target,
        checksum,
    })
}

pub fn install(project_root: &Path, manifest: &Manifest) -> Result<Vec<Installed>, String> {
    install_inner(project_root, manifest, false)
}

pub fn update(project_root: &Path, manifest: &Manifest) -> Result<Vec<Installed>, String> {
    install_inner(project_root, manifest, true)
}

fn install_inner(
    project_root: &Path,
    manifest: &Manifest,
    update: bool,
) -> Result<Vec<Installed>, String> {
    let mut all_dependencies = manifest.dependencies.clone();
    all_dependencies.extend(manifest.dev_dependencies.clone());
    if all_dependencies.is_empty() {
        write_lock(&lock_path(project_root), &[])?;
        return Ok(Vec::new());
    }

    let locked: HashMap<String, Version> = if update {
        HashMap::new()
    } else {
        read_lock(&lock_path(project_root))?
            .into_iter()
            .filter_map(|package| package.version.map(|version| (package.name, version)))
            .collect()
    };
    let needs_registry = all_dependencies
        .iter()
        .any(|dependency| matches!(dependency.source, DependencySource::Registry));
    let registry = if needs_registry {
        let registry = registry_root(manifest, project_root)?;
        if !registry.is_dir() {
            return Err(format!(
                "registry directory not found: {}",
                registry.display()
            ));
        }
        registry
    } else {
        PathBuf::new()
    };
    let resolved = resolve_dependencies(project_root, manifest, &registry, &locked)?;
    let installed_root = installed_root(project_root);
    std::fs::create_dir_all(&installed_root)
        .map_err(|err| format!("cannot create {}: {}", installed_root.display(), err))?;

    let mut installed = Vec::new();
    for package in resolved {
        let target = match &package.source {
            LockSource::Registry(_) => {
                let version = package.version.expect("registry package has a version");
                let target = installed_root.join(&package.name).join(version.to_string());
                if !target.exists() {
                    copy_dir(&package.source_dir, &target)?;
                }
                target
            }
            LockSource::Path(_) => package.source_dir.clone(),
        };
        installed.push(Installed {
            name: package.name,
            version: package.version,
            source: package.source,
            directory: target,
            checksum: package.checksum,
            dependencies: package.dependencies,
        });
    }
    let lock_entries: Vec<LockedPackage> = installed
        .iter()
        .map(|package| LockedPackage {
            name: package.name.clone(),
            version: package.version,
            source: package.source.clone(),
            checksum: package.checksum.clone(),
            dependencies: package.dependencies.clone(),
        })
        .collect();
    write_lock(&lock_path(project_root), &lock_entries)?;
    Ok(installed)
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

    #[test]
    fn checksum_is_stable_and_content_sensitive() {
        let dir = std::env::temp_dir().join(format!(
            "mita-checksum-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.mita"), "one").unwrap();
        let first = checksum_dir(&dir).unwrap();
        assert_eq!(first, checksum_dir(&dir).unwrap());
        std::fs::write(dir.join("a.mita"), "two").unwrap();
        assert_ne!(first, checksum_dir(&dir).unwrap());
        let _ = std::fs::remove_dir_all(dir);
    }
}
