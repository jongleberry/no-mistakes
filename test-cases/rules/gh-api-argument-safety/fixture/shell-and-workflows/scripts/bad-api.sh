#!/usr/bin/env bash
set -euo pipefail
gh api repos/a/b/issues?page=2
gh api repos/a/b/issues*
gh api repos/a/b/issues[0]
gh api repos/a/b/issues&per_page=100
gh api repos/a/b/issues -f page=2
gh api repos/a/b/issues -F page=2
gh api repos/a/b/issues --field page=2
gh api repos/a/b/issues --raw-field page=2
env -u FOO GH_HOST=example.com gh api repos/a/b/issues?page=2
GH_HOST=example.com gh api repos/a/b/issues?page=2
command gh api repos/a/b/issues?page=2
exec gh api repos/a/b/issues?page=2
time gh api repos/a/b/issues?page=2
echo $(gh api repos/a/b/issues?page=2)
gh api repos/a/b/issues?page=2 | jq .
# no-mistakes-disable-next-line gh-api-argument-safety -- reviewed legacy call
gh api repos/a/b/issues?page=3
gh api repos/a/b/issues?page=4 # no-mistakes-disable-line gh-api-argument-safety -- reviewed legacy call
gh api repos/a/b/issues?page=5
