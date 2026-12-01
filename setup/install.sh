#!/usr/bin/env bash
#
# Installs the MITA interpreter and compiler for the setup-mita action.
#
# Environment, set by action.yml:
#   INPUT_VERSION  requested release, with or without a leading "v"; empty aims
#                  at the action ref, then at the latest release
#   INPUT_SOURCE   "true" builds from source instead of downloading a release
#   INPUT_REF      git ref to build when INPUT_SOURCE is true
#   ACTION_REF     ref the action was invoked at
#   ACTION_REPO    repository the action came from
#   ACTION_PATH    directory holding the action
#   TOKEN          token used for the latest-release lookup
#
# The script runs on Linux, macOS, and Windows (Git Bash), so it sticks to
# bash 3.2 features and to tools that ship with the hosted runners.
set -euo pipefail

log() { printf 'setup-mita: %s\n' "$*" >&2; }
fail() {
  printf '::error title=setup-mita::%s\n' "$*" >&2
  exit 1
}

truthy() {
  case "$1" in
    1 | true | TRUE | True | yes | on) return 0 ;;
    *) return 1 ;;
  esac
}

detect_os() {
  case "${RUNNER_OS:-}" in
    Linux) printf 'linux' && return 0 ;;
    macOS) printf 'darwin' && return 0 ;;
    Windows) printf 'windows' && return 0 ;;
  esac
  case "$(uname -s)" in
    Linux) printf 'linux' ;;
    Darwin) printf 'darwin' ;;
    MINGW* | MSYS* | CYGWIN*) printf 'windows' ;;
    *) fail "unsupported operating system: $(uname -s)" ;;
  esac
}

detect_arch() {
  case "${RUNNER_ARCH:-}" in
    X64) printf 'amd64' && return 0 ;;
    ARM64) printf 'arm64' && return 0 ;;
    X86) printf '386' && return 0 ;;
  esac
  case "$(uname -m)" in
    x86_64 | amd64) printf 'amd64' ;;
    aarch64 | arm64) printf 'arm64' ;;
    i386 | i486 | i586 | i686) printf '386' ;;
    *) fail "unsupported architecture: $(uname -m)" ;;
  esac
}

binary_name() {
  case "$1" in
    windows) printf 'mita.exe' ;;
    *) printf 'mita' ;;
  esac
}

is_release_tag() {
  [[ "$1" =~ ^v?[0-9]+\.[0-9]+\.[0-9]+([-+][0-9A-Za-z.+-]+)?$ ]]
}

safe_version() {
  [[ "$1" =~ ^[0-9A-Za-z][0-9A-Za-z.+-]*$ ]]
}

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{ print $1 }'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{ print $1 }'
  elif command -v openssl >/dev/null 2>&1; then
    openssl dgst -sha256 -r "$1" | awk '{ print $1 }'
  else
    fail "no sha256sum, shasum, or openssl found to verify the download"
  fi
}

github_api() {
  if [ -n "${TOKEN:-}" ]; then
    curl -fsSL --retry 3 -H 'Accept: application/vnd.github+json' \
      -H "Authorization: Bearer ${TOKEN}" "$1"
  else
    curl -fsSL --retry 3 -H 'Accept: application/vnd.github+json' "$1"
  fi
}

latest_version() {
  local tag
  tag="$(github_api "https://api.github.com/repos/${repo}/releases/latest" 2>/dev/null |
    tr ',' '\n' |
    sed -n 's/.*"tag_name":[[:space:]]*"\([^"]*\)".*/\1/p' |
    head -n 1 || true)"
  printf '%s' "${tag#v}"
}

download() {
  local url="$1" out="$2"
  curl -fsSL --retry 3 --retry-delay 2 -o "$out" "$url"
}

emit_outputs() {
  local version="$1" binary="$2" directory="$3" gha_directory="$3"
  if [ "$(detect_os)" = "windows" ] && command -v cygpath >/dev/null 2>&1; then
    # The runner hands GITHUB_PATH entries to cmd, PowerShell, and bash steps,
    # so record a native path even though this script is running in Git Bash.
    gha_directory="$(cygpath -w "$directory")"
  fi
  if [ -n "${GITHUB_PATH:-}" ]; then
    printf '%s\n' "$gha_directory" >>"$GITHUB_PATH"
  fi
  if [ -n "${GITHUB_OUTPUT:-}" ]; then
    printf 'version=%s\nmita=%s\nbin=%s\n' "$version" "$binary" "$directory" \
      >>"$GITHUB_OUTPUT"
  fi
  log "installed mita ${version} at ${binary}"
}

install_release() {
  local version="$1" os arch name base tmp directory archive checksums expected actual
  os="$(detect_os)"
  arch="$(detect_arch)"
  safe_version "$version" || fail "invalid version: ${version}"

  name="mita_${version}_${os}_${arch}"
  base="https://github.com/${repo}/releases/download/v${version}"
  tmp="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/setup-mita-${version}-${os}-${arch}"
  archive="${tmp}/${name}.tar.gz"
  checksums="${tmp}/mita_${version}_checksums.txt"
  directory="${install_root}/mita/${version}/${os}-${arch}"

  log "downloading ${name}.tar.gz from ${base}"
  rm -rf "$tmp"
  mkdir -p "$tmp"
  download "${base}/${name}.tar.gz" "$archive" ||
    fail "no release asset ${name}.tar.gz at ${base}; set source: true to build from a ref instead"

  if download "${base}/mita_${version}_checksums.txt" "$checksums"; then
    expected="$(awk -v file="${name}.tar.gz" '$2 == file { print $1; exit }' "$checksums")"
    [ -n "$expected" ] || fail "${checksums} does not list ${name}.tar.gz"
    actual="$(sha256_of "$archive")"
    [ "$actual" = "$expected" ] ||
      fail "checksum mismatch for ${name}.tar.gz: expected ${expected}, got ${actual}"
    log "checksum verified"
  else
    log "warning: no checksums file for ${version}; skipping verification"
  fi

  rm -rf "$directory"
  mkdir -p "$directory"
  tar -xzf "$archive" -C "$directory"

  binary="${directory}/$(binary_name "$os")"
  [ -f "$binary" ] || fail "the ${name} archive does not contain $(binary_name "$os")"
  chmod +x "$binary" 2>/dev/null || true

  # Release assets named mita_<version>_... also exist for the 2023 Go
  # implementation, which has no --version flag, so check what the binary
  # actually reports instead of trusting the file name.
  reported="$("$binary" --version 2>/dev/null | awk 'NR == 1 { print $2 }' || true)"
  [ "$reported" = "$version" ] ||
    fail "the ${name} asset does not contain mita ${version} (it reports '${reported:-nothing}'); releases from before the Rust rewrite cannot be used, so set source: true or choose a newer version"

  emit_outputs "$version" "$binary" "$directory"
}

build_from_source() {
  local ref="$1" os slug source directory binary version

  os="$(detect_os)"
  command -v cargo >/dev/null 2>&1 ||
    fail "cargo is not installed; add dtolnay/rust-toolchain before setup-mita, or install a release instead"

  source=""
  if [ -n "${ACTION_PATH:-}" ] && [ -f "${ACTION_PATH}/Cargo.toml" ]; then
    # The action checkout already sits at the action ref: build it instead of
    # cloning the same commit again. An explicit ref overrides it.
    if [ -z "${INPUT_REF:-}" ] || [ "${INPUT_REF}" = "${ACTION_REF:-}" ]; then
      source="$ACTION_PATH"
      log "building the action checkout at ${source}"
    fi
  fi
  if [ -z "$source" ]; then
    source="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/setup-mita-src"
    rm -rf "$source"
    mkdir -p "$source"
    log "fetching ${repo} at ${ref}"
    GIT_TERMINAL_PROMPT=0 git init -q "$source"
    GIT_TERMINAL_PROMPT=0 git -C "$source" remote add origin "https://github.com/${repo}.git"
    GIT_TERMINAL_PROMPT=0 git -C "$source" fetch -q --depth 1 origin "$ref" ||
      fail "could not fetch ${repo} at ref '${ref}'"
    git -C "$source" checkout -q --detach FETCH_HEAD
  fi

  slug="$(printf '%s' "$ref" | tr -c 'A-Za-z0-9._-' '-')"
  directory="${install_root}/mita/source/${os}-${slug:-main}"
  rm -rf "$directory"
  log "building mita from source (this takes a minute)"
  cargo install --path "$source" --locked --root "$directory" --force

  binary="${directory}/bin/$(binary_name "$os")"
  [ -f "$binary" ] || fail "cargo install did not produce ${binary}"
  version="$("$binary" --version | awk '{ print $2 }')"

  emit_outputs "$version" "$binary" "${directory}/bin"
}

repo="${ACTION_REPO:-mitalang/mita}"
install_root="${RUNNER_TOOL_CACHE:-${RUNNER_TEMP:-/tmp}}"
ref="${INPUT_REF:-${ACTION_REF:-}}"
[ -n "$ref" ] || ref="main"
version="${INPUT_VERSION:-}"
version="${version#v}"

if truthy "${INPUT_SOURCE:-false}"; then
  build_from_source "$ref"
else
  if [ -z "$version" ] || [ "$version" = "latest" ]; then
    if is_release_tag "${ACTION_REF:-}"; then
      version="${ACTION_REF#v}"
    else
      version="$(latest_version)"
      [ -n "$version" ] ||
        fail "could not find a release for ${repo}; set source: true to build from ref '${ref}'"
    fi
  fi
  install_release "$version"
fi
