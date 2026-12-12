#!/usr/bin/env bash
set -euo pipefail

retryable() {
  local log=$1
  if [[ $log == *'checksum failed for '* && $log == *'this is likely due to an ongoing update of the official release server'* ]]; then
    return 0
  fi
  [[ $log == *'could not download'* || $log == *'error downloading'* ]] &&
    grep -Eiq 'timed out|timeout|connection (reset|refused|aborted)|temporary failure in name resolution|unexpected eof|\(os error 100(53|54|60|61)\)|status code[: ]+(408|429|50[0234])([^0-9]|$)' <<< "$log"
}

install_toolchain() {
  local attempt log result
  for attempt in 1 2 3 4 5; do
    if log=$(rustup toolchain install "$@" 2>&1); then
      printf '%s\n' "$log"
      return 0
    else
      result=$?
    fi
    printf '%s\n' "$log" >&2
    if [[ $attempt == 5 ]] || ! retryable "$log"; then
      return "$result"
    fi
    echo "Retrying rustup toolchain install in 30 seconds (retry $attempt of 4)" >&2
    sleep 30
  done
}

# Hosted runners already provide rustup. Keep the compiler cache key compatible
# with dtolnay/rust-toolchain so changing installers does not invalidate caches.
args=("$CHANNEL" --profile minimal --no-self-update)
if [[ -n $COMPONENTS ]]; then
  args+=(--component "${COMPONENTS// /}")
fi
install_toolchain "${args[@]}"
rustup default "$CHANNEL"
version=$(rustc +"$CHANNEL" --version --verbose)
printf '%s\n' "$version"
date=$(sed -n 's/^commit-date: //p' <<< "$version")
hash=$(sed -n 's/^commit-hash: //p' <<< "$version")
echo "cachekey=${date//-/}${hash:0:4}" >> "$GITHUB_OUTPUT"
# rust-cache includes CARGO_* in its environment hash.
if [[ -z ${CARGO_HOME:-} ]]; then
  if [[ ${RUNNER_OS:-} == Windows ]]; then
    CARGO_HOME="$USERPROFILE\.cargo"
  else
    CARGO_HOME="$HOME/.cargo"
  fi
fi
echo "CARGO_HOME=$CARGO_HOME" >> "$GITHUB_ENV"
if [[ -z ${CARGO_INCREMENTAL+set} ]]; then
  echo CARGO_INCREMENTAL=0 >> "$GITHUB_ENV"
fi
if [[ -z ${CARGO_TERM_COLOR+set} ]]; then
  echo CARGO_TERM_COLOR=always >> "$GITHUB_ENV"
fi
