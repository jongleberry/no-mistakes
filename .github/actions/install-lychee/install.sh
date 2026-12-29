#!/usr/bin/env bash
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/../download-tool.sh"

base_temp=${RUNNER_TEMP:-}
if [[ -z $base_temp ]]; then
  base_temp=${TMPDIR:-/tmp}
fi
bin_dir="$base_temp/lychee/bin"
work_root=$(mktemp -d "$base_temp/install-lychee.XXXXXX")
cleanup() {
  rm -rf -- "$work_root"
}
trap cleanup EXIT

fail() {
  echo "install-lychee: $*" >&2
  exit 1
}

host_os=$(uname -s)
host_arch=$(uname -m)
if [[ $host_arch == arm64 ]]; then
  host_arch=aarch64
fi
if [[ $host_os != Linux || ($host_arch != x86_64 && $host_arch != aarch64) ]]; then
  fail "unsupported host $host_os/$host_arch; the pinned checksum table covers Linux x86_64 and aarch64"
fi
version=${LYCHEE_VERSION:-}
if [[ -z $version ]]; then
  fail "LYCHEE_VERSION must name an exact Lychee version"
fi
case "$version:$host_arch" in
  v0.25.0:x86_64)
    sha256=740b9737c542a8fb3f78e1c56542b72963b510c7183c2af15730d6f050d6481f
    ;;
  v0.25.0:aarch64)
    sha256=1efac07014185d7e4b14e7f06348648694ecad6b52dcd0fe2478201773d70d8b
    ;;
  *)
    fail "no pinned SHA-256 for lychee@$version on linux/$host_arch; update install-lychee with the reviewed checksum"
    ;;
esac

target="$host_arch-unknown-linux-gnu"
archive_name="lychee-$target.tar.gz"
download_url="https://github.com/lycheeverse/lychee/releases/download/lychee-$version/$archive_name"
archive="$work_root/$archive_name"
extract="$work_root/extract"
binary="$extract/lychee-$target/lychee"
tool_version="lychee@$version"
mkdir -p -- "$extract" "$bin_dir"

echo "Installing $tool_version for linux/$host_arch"
if ! download_verified "$sha256" "$archive" "$tool_version" curl_archive "$download_url"; then
  exit 1
fi
if ! tar -xzf "$archive" -C "$extract"; then
  echo "Unable to extract $tool_version" >&2
  exit 1
fi
if [[ ! -f $binary ]]; then
  echo "Archive for $tool_version did not contain lychee" >&2
  exit 1
fi
install -m 0755 "$binary" "$bin_dir/lychee"
echo "Installed $tool_version at $bin_dir/lychee"
if [[ -n ${GITHUB_PATH:-} ]]; then
  printf '%s\n' "$bin_dir" >> "$GITHUB_PATH"
fi
