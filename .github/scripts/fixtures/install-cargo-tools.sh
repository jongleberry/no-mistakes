#!/usr/bin/env bash
uname() {
  if [[ $1 == -s ]]; then echo Linux; else echo x86_64; fi
}
curl_calls=0
checksum_calls=0
tar_calls=0
curl() {
  curl_calls=$((curl_calls+1))
  printf 'curl %s\n' "$*" >> "$CALL_LOG"
  output=
  while (($#)); do
    if [[ $1 == -o ]]; then
      shift
      output=$1
    fi
    shift
  done
  if (( curl_calls <= CURL_FAILURES )); then
    echo 'curl: (28) Operation timed out' >&2
    printf '%s' "$CURL_HTTP_CODE"
    return "$CURL_FAILURE_STATUS"
  fi
  printf 'archive' > "$output"
}
sha256sum() {
  if [[ $# == 0 ]]; then
    printf '%064d  -\n' 0
    return
  fi
  checksum_calls=$((checksum_calls+1))
  printf 'sha256sum %s\n' "$*" >> "$CALL_LOG"
  input=$(cat)
  printf 'checksum %s\n' "$input" >> "$CALL_LOG"
  if (( checksum_calls <= CHECKSUM_FAILURES )); then
    echo archive: FAILED
    return 1
  fi
  echo archive: OK
}
tar() {
  tar_calls=$((tar_calls+1))
  printf 'tar %s\n' "$*" >> "$CALL_LOG"
  dest=
  archive=
  while (($#)); do
    if [[ $1 == -C ]]; then
      shift
      dest=$1
    elif [[ $1 == *.tar.gz ]]; then
      archive=$1
    fi
    shift
  done
  mock_binary=$(basename -- "$archive" .tar.gz)
  cp "$0" "$dest/$mock_binary"
}
sleep() {
  printf 'sleep %s\n' "$*" >> "$CALL_LOG"
}
source .github/actions/install-cargo-tools/install.sh
printf 'counts curl=%s checksum=%s tar=%s\n' "$curl_calls" "$checksum_calls" "$tar_calls" >> "$CALL_LOG"
