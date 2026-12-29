#!/usr/bin/env bash
set -euo pipefail

max_attempts=5
retry_delays=(5 15 30 60)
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
  local archive=$1 expected=$2
  if ! command -v sha256sum > /dev/null 2>&1; then
    fail "sha256sum is required to verify downloaded cargo tools"
  fi
  if sha256sum -c - <<< "$expected  $archive"; then
    return 0
  fi
  local actual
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
  if ! download_verified "$download_url" "$sha256" "$archive" "$tool@$version"; then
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
