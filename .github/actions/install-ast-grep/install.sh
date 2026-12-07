#!/usr/bin/env bash
set -euo pipefail

if command -v ast-grep >/dev/null 2>&1; then
  exit 0
fi

dir="${RUNNER_TEMP:?RUNNER_TEMP is required}/ast-grep-zip"
zip="$dir/ast-grep.zip"
sha="611f9e5e76f2611ecea1a35dd3468ceedf600641a11224b80341d79c6ee7b9dd"
if [ -f "$zip" ] && ! echo "$sha  $zip" | sha256sum -c - >/dev/null 2>&1; then
  rm -f "$zip"
fi
if [ ! -f "$zip" ]; then
  mkdir -p "$dir"
  for attempt in 1 2; do
    timeout 60 gh release download 0.44.1 -R ast-grep/ast-grep -p app-x86_64-unknown-linux-gnu.zip -O "$zip" --clobber 2>"$dir/err" && break
    cat "$dir/err" >&2
    if grep -qE 'release not found|no assets match|HTTP (401|403|404)' "$dir/err"; then
      echo "ast-grep release download failed permanently; check the tag and asset name" >&2
      exit 1
    fi
    [ "$attempt" -lt 2 ] || {
      echo "ast-grep release download failed after $attempt attempts" >&2
      exit 1
    }
    sleep 3
  done
  rm -f "$dir/err"
fi

echo "$sha  $zip" | sha256sum -c -
bin_dir="$RUNNER_TEMP/ast-grep-bin"
mkdir -p "$bin_dir"
python3 -c 'import sys, zipfile; zipfile.ZipFile(sys.argv[1]).extract("ast-grep", sys.argv[2])' "$zip" "$bin_dir"
chmod 0755 "$bin_dir/ast-grep"
echo "$bin_dir" >> "${GITHUB_PATH:?GITHUB_PATH is required}"
