#!/usr/bin/env bash
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/../download-tool.sh"

base_temp=${RUNNER_TEMP:-}
if [[ -z $base_temp ]]; then
  base_temp=${TMPDIR:-/tmp}
fi
bin_dir="$base_temp/cargo-tools/bin"
work_root=$(mktemp -d "$base_temp/install-cargo-tools.XXXXXX")
cleanup() {
  rm -rf -- "$work_root"
}
trap cleanup EXIT

fail() {
  echo "install-cargo-tools: $*" >&2
  exit 1
}

resolve_download() {
  local tool=$1 version=$2 arch=$3 target
  case "$tool:$version:$arch" in
    cargo-nextest:0.9.151:x86_64)
      sha256=1d4ce302b820c41f4b89c5fb9bce45f0f0c94882c1cf08fc360caf08be6e7df4
      ;;
    cargo-nextest:0.9.151:aarch64)
      sha256=3e35e8f6913af92558ba09d7155f74e35dd1f0024ef3cd891637433ae4eacbdd
      ;;
    cargo-llvm-cov:0.9.0:x86_64)
      sha256=bc2122fd7bd9b6d3eb371690ed085f82e5a8bf1851f4645ef521d12ed04b2616
      ;;
    cargo-llvm-cov:0.9.0:aarch64)
      sha256=3c299780e109d59fd77044e64734421d43c0067b92937a49be302fee66d04727
      ;;
    *)
      fail "no pinned SHA-256 for $tool@$version on linux/$arch; update install-cargo-tools with the reviewed checksum"
      ;;
  esac
  case $tool in
    cargo-nextest)
      target="$arch-unknown-linux-gnu"
      download_url="https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-$version/cargo-nextest-$version-$target.tar.gz"
      ;;
    cargo-llvm-cov)
      target="$arch-unknown-linux-musl"
      download_url="https://github.com/taiki-e/cargo-llvm-cov/releases/download/v$version/cargo-llvm-cov-$target.tar.gz"
      ;;
    *)
      fail "unsupported cargo tool: $tool"
      ;;
  esac
}

install_tool() {
  local spec=$1 tool version archive extract binary
  if [[ $spec != *@* || $spec == *@*@* ]]; then
    fail "tool spec must include an exact version: $spec"
  fi
  tool=${spec%%@*}
  version=${spec##*@}
  if [[ -z $tool || -z $version ]]; then
    fail "tool spec must include an exact version: $spec"
  fi
  case $tool in
    cargo-nextest | cargo-llvm-cov) ;;
    *) fail "unsupported cargo tool: $tool" ;;
  esac
  resolve_download "$tool" "$version" "$host_arch"
  archive="$work_root/$tool.tar.gz"
  extract="$work_root/$tool"
  binary="$extract/$tool"
  mkdir -p -- "$extract"
  echo "Installing $tool@$version for linux/$host_arch"
  if ! download_verified "$sha256" "$archive" "$tool@$version" curl_archive "$download_url"; then
    return 1
  fi
  if ! tar -xzf "$archive" -C "$extract"; then
    echo "Unable to extract $tool@$version" >&2
    return 1
  fi
  if [[ ! -f $binary ]]; then
    echo "Archive for $tool@$version did not contain $tool" >&2
    return 1
  fi
  install -m 0755 "$binary" "$bin_dir/$tool"
  echo "Installed $tool@$version at $bin_dir/$tool"
}

host_os=$(uname -s)
host_arch=$(uname -m)
if [[ $host_arch == arm64 ]]; then
  host_arch=aarch64
fi
if [[ $host_os != Linux || ($host_arch != x86_64 && $host_arch != aarch64) ]]; then
  fail "unsupported host $host_os/$host_arch; the pinned checksum table currently covers Linux x86_64 and aarch64"
fi

if [[ -z ${TOOLS:-} ]]; then
  fail "TOOLS must name at least one exact cargo tool version"
fi
mkdir -p -- "$bin_dir"
tools_input=${TOOLS//,/ }
read -r -a specs <<< "$tools_input"
if ((${#specs[@]} == 0)); then
  fail "TOOLS must name at least one exact cargo tool version"
fi
for spec in "${specs[@]}"; do
  install_tool "$spec"
done
if [[ -n ${GITHUB_PATH:-} ]]; then
  printf '%s\n' "$bin_dir" >> "$GITHUB_PATH"
fi
