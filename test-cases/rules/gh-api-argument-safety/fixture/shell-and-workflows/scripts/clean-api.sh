#!/usr/bin/env bash
set -euo pipefail
gh api 'repos/a/b/issues?page=2'
gh api "repos/a/b/issues?page=2"
gh api "$ENDPOINT"
gh api $'repos/a/b/issues?page=2'
gh api repos/a/b/issues\?page=2
gh api repos/a/b/issues\*
gh api repos/a/b/issues\[0\]
gh api repos/a/b/issues\&per_page=100
gh api repos/a/b/issues &
gh api repos/a/b/issues && echo ok
gh api -X GET repos/a/b/issues -F page=2
gh api --input payload.json -X POST repos/a/b/issues
gh pr list --limit 5
curl https://api.example.com/issues?page=2
