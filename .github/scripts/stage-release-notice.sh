#!/usr/bin/env bash
set -euo pipefail

notice=crates/no-mistakes-tree-sitter-dockerfile/LICENSE
destination="${1:?release asset directory}/LICENSE-tree-sitter-dockerfile"
cp "$notice" "$destination"
cmp "$notice" "$destination"
