#!/usr/bin/env bash
set -euo pipefail
timeout 60 git fetch --tags
git push --tags
