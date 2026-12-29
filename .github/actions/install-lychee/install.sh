#!/usr/bin/env bash
set -euo pipefail

max_attempts=5
retry_delays=(5 15 30 60)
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

curl_options=(
  --proto '=https'
  --tlsv1.2
  -fsSL
  --connect-timeout 10
  --speed-time 10
  --speed-limit 524288
  --max-time 35
)

verify_checksum() {
  local archive=$1 expected=$2 actual
  if ! command -v sha256sum > /dev/null 2>&1; then
    fail "sha256sum is required to verify the downloaded Lychee archive"
  fi
  if sha256sum -c - <<< "$expected  $archive"; then
    return 0
  fi
  actual=$(sha256sum < "$archive") || return 1
  echo "SHA-256 mismatch: expected $expected, actual ${actual%% *}" >&2
  return 1
}

retryable_download_failure() {
  local curl_status=$1 http_code=$2
  case $curl_status in
    6 | 7 | 18 | 28 | 35 | 52 | 55 | 56 | 92) return 0 ;;
    22)
      if [[ $http_code == 408 || $http_code == 429 || $http_code == 5[0-9][0-9] ]]; then
        return 0
      fi
      ;;
  esac
  return 1
}

download_verified() {
  local url=$1 expected=$2 archive=$3 tool_version=$4
  local attempt curl_status delay http_code http_code_file
  for ((attempt = 1; attempt <= max_attempts; attempt++)); do
    http_code_file="$archive.http-code"
    rm -f -- "$archive" "$http_code_file"
    echo "Downloading $tool_version (attempt $attempt of $max_attempts)"
    if curl "${curl_options[@]}" --write-out '%{http_code}' -o "$archive" "$url" > "$http_code_file"; then
      if verify_checksum "$archive" "$expected"; then
        return 0
      fi
      echo "Checksum verification failed for $tool_version" >&2
    else
      curl_status=$?
      echo "Download failed for $tool_version" >&2
      http_code=
      if [[ -f $http_code_file ]]; then
        http_code=$(<"$http_code_file")
      fi
      if ! retryable_download_failure "$curl_status" "$http_code"; then
        echo "Download failure for $tool_version is not retryable" >&2
        return "$curl_status"
      fi
    fi
    if ((attempt < max_attempts)); then
      delay=${retry_delays[$((attempt - 1))]}
      echo "Retrying $tool_version in $delay seconds" >&2
      sleep "$delay"
    fi
  done
  echo "Download of $tool_version failed after $max_attempts attempts" >&2
  return 1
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
  v0.24.2:x86_64)
    sha256=1f4e0ef7f6554a6ed33dd7ac144fb2e1bbed98598e7af973042fc5cd43951c9a
    ;;
  v0.24.2:aarch64)
    sha256=91a7bd65685da41b90ccb9bc867a3d649a7818042dae04ff405e55a25bddee4c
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
if ! download_verified "$download_url" "$sha256" "$archive" "$tool_version"; then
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
