#!/usr/bin/env bash

max_attempts=5
retry_delays=(5 15 30 60)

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
    echo "sha256sum is required to verify downloaded tools" >&2
    exit 1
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

# A transfer returns 1 for transient errors and 2 for permanent errors.
curl_archive() {
  local url=$1 archive=$2 status
  if curl "${curl_options[@]}" --write-out '%{http_code}' -o "$archive" "$url" > "$archive.http-code"; then
    return 0
  else
    status=$?
  fi
  if retryable_download_failure "$status" "$(<"$archive.http-code")"; then
    return 1
  fi
  return 2
}

download_verified() {
  local expected=$1 archive=$2 tool_version=$3
  shift 3
  local attempt delay status
  for ((attempt = 1; attempt <= max_attempts; attempt++)); do
    rm -f -- "$archive" || return 1
    echo "Downloading $tool_version (attempt $attempt of $max_attempts)"
    if "$@" "$archive"; then
      if verify_checksum "$archive" "$expected"; then
        return 0
      fi
      echo "Checksum verification failed for $tool_version" >&2
    else
      status=$?
      echo "Download failed for $tool_version" >&2
      if ((status != 1)); then
        echo "Download failure for $tool_version is not retryable" >&2
        return "$status"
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
