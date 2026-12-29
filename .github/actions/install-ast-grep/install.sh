#!/usr/bin/env bash
set -euo pipefail

if command -v ast-grep >/dev/null 2>&1; then
  exit 0
fi

dir="${RUNNER_TEMP:?RUNNER_TEMP is required}/ast-grep-zip"
zip="$dir/ast-grep.zip"
sha="611f9e5e76f2611ecea1a35dd3468ceedf600641a11224b80341d79c6ee7b9dd"
source "$(dirname "${BASH_SOURCE[0]}")/../download-tool.sh"
# Keep authenticated downloads within the three-minute caller timeout.
max_attempts=2
retry_delays=(3)
fetch_ast_grep() {
  local error
  if error=$(timeout 60 gh release download 0.44.1 -R ast-grep/ast-grep -p app-x86_64-unknown-linux-gnu.zip -O "$1" --clobber 2>&1); then
    return 0
  fi
  echo "$error" >&2
  if grep -qE 'release not found|no assets match|HTTP (401|403|404)' <<< "$error"; then
    return 2
  fi
  return 1
}

if [[ ! -f $zip ]] || ! verify_checksum "$zip" "$sha"; then
  mkdir -p "$dir"
  download_verified "$sha" "$zip" ast-grep fetch_ast_grep
fi

bin_dir="$RUNNER_TEMP/ast-grep-bin"
mkdir -p "$bin_dir"
python3 -c 'import sys, zipfile; zipfile.ZipFile(sys.argv[1]).extract("ast-grep", sys.argv[2])' "$zip" "$bin_dir"
chmod 0755 "$bin_dir/ast-grep"
echo "$bin_dir" >> "${GITHUB_PATH:?GITHUB_PATH is required}"
