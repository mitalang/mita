#!/usr/bin/env bash
#
# Installs the LLVM/MLIR 19 toolchain that `mita sada` needs to emit native
# Linux ELF binaries. Called by the setup-mita action when native is true.
set -euo pipefail

log() { printf 'setup-mita: %s\n' "$*" >&2; }
fail() {
  printf '::error title=setup-mita::%s\n' "$*" >&2
  exit 1
}

[ "${RUNNER_OS:-Linux}" = "Linux" ] ||
  fail "native: true needs a Linux runner, not ${RUNNER_OS}"

llvm_bin=/usr/lib/llvm-19/bin

if [ -x "$llvm_bin/mlir-translate" ] && [ -x "$llvm_bin/llc" ] &&
  [ -x "$llvm_bin/clang" ] && [ -x "$llvm_bin/ld.lld" ]; then
  log "LLVM/MLIR 19 is already installed"
else
  log "installing llvm-19, mlir-19-tools, clang-19, and lld-19"
  if [ "$(id -u)" -eq 0 ]; then
    apt-get update -qq
    apt-get install -y --no-install-recommends llvm-19 mlir-19-tools clang-19 lld-19
  else
    sudo apt-get update -qq
    sudo apt-get install -y --no-install-recommends llvm-19 mlir-19-tools clang-19 lld-19
  fi
fi

for tool in mlir-translate llc clang ld.lld; do
  [ -x "$llvm_bin/$tool" ] ||
    fail "LLVM/MLIR 19 did not provide $llvm_bin/$tool; native builds need Ubuntu 24.04 or the LLVM 19 apt packages"
done

# The versioned binaries keep their plain names inside /usr/lib/llvm-19/bin,
# so putting that directory first on PATH satisfies the native backend's tool
# discovery on later steps.
if [ -n "${GITHUB_PATH:-}" ]; then
  printf '%s\n' "$llvm_bin" >>"$GITHUB_PATH"
fi

"$llvm_bin/mlir-translate" --version >&2
