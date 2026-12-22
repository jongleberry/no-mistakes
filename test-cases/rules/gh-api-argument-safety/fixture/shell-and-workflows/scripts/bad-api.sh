#!/usr/bin/env bash
set -euo pipefail
gh api repos/a/b/issues?page=2
gh api repos/a/b/issues*
gh api repos/a/b/issues[0]
gh api repos/a/b/issues&per_page=100
