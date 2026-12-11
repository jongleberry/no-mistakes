#!/usr/bin/env bash
set -euo pipefail

case "${1:-}" in
  --check|--write) ;;
  *) echo "usage: bash .github/scripts/skills-index.sh --check|--write" >&2; exit 2 ;;
esac

repo_root=$(git rev-parse --show-toplevel)
dirs=("$repo_root/plugins/no-mistakes/skills" "$repo_root/plugins/no-mistakes-rules/skills")
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
cd "$scratch"

# Keep the generator and its locked dependencies at the same upstream commit.
url=https://raw.githubusercontent.com/jongleberry/ratchet-stack/d5082ac464997bb8e64488faa3bff28567e8153d/.github/actions/skills-index
curl --fail --silent --show-error --connect-timeout 5 --max-time 20 --output skills_index.py "$url/skills_index.py"
curl --fail --silent --show-error --connect-timeout 5 --max-time 20 --output requirements.txt "$url/requirements.txt"
shasum --algorithm 256 --check <<'SUMS'
09da0265422c48ffbbe6eb1ce18b14dcaf753b41b3cbfd5a6fefd06c42f80b00  skills_index.py
0ea47d159de827da5f5218fbe4f2ac380af0fdda6c675cb747558ef64e4b597e  requirements.txt
SUMS
python3 -I -m venv .venv
.venv/bin/python3 -I -m pip --isolated install --require-hashes --no-deps --only-binary=:all: \
  --disable-pip-version-check --timeout 10 --retries 1 -r requirements.txt

if [[ "$1" == --write ]]; then
  .venv/bin/python3 -I skills_index.py "${dirs[@]}"
else
  # Read the real checkout so the generator sees Git's file inventory and filters.
  # Write its output to scratch so the check never overwrites a committed index.
  .venv/bin/python3 -I - "${dirs[@]}" <<'PYTHON'
import runpy
import sys
from pathlib import Path

generator = runpy.run_path("skills_index.py")
for directory in map(Path, sys.argv[1:]):
    try:
        expected = generator["build"](directory)
    except generator["SkillFolderError"] as error:
        sys.exit(f"error: {error}")
    Path(directory.parent.name + ".json").write_text(expected, encoding="utf-8")
PYTHON

  result=0
  for dir in "${dirs[@]}"; do
    plugin=$(basename "$(dirname "$dir")")
    index="plugins/$plugin/skills/index.json"
    (cd "$repo_root" && node .github/scripts/compare-skills-index.mts "$index" "$scratch/$plugin.json") || result=1
  done
  exit "$result"
fi
