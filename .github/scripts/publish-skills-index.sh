#!/usr/bin/env bash
set -euo pipefail

branch=bot/skills-index
git add -- plugins/no-mistakes/skills/index.json plugins/no-mistakes-rules/skills/index.json
if git diff --cached --quiet; then
  exit 0
fi

export GIT_AUTHOR_NAME='github-actions[bot]'
export GIT_AUTHOR_EMAIL='41898282+github-actions[bot]@users.noreply.github.com'
export GIT_COMMITTER_NAME="$GIT_AUTHOR_NAME"
export GIT_COMMITTER_EMAIL="$GIT_AUTHOR_EMAIL"
git -c core.hooksPath=/dev/null commit -m 'chore: refresh OpenCode skills indexes'
timeout 40s git -c core.hooksPath=/dev/null -c credential.helper= -c 'credential.helper=!gh auth git-credential' \
  push origin "+HEAD:refs/heads/$branch"

# Pushing to an open PR updates it in place. A merged or closed PR needs a new one.
open_pr=$(timeout 30s gh pr list --head "$branch" --base main --state open --json number --jq '.[0].number')
if [[ -z "$open_pr" ]]; then
  timeout 40s gh pr create --head "$branch" --base main \
    --title 'chore: refresh OpenCode skills indexes' \
    --body 'Refresh the generated OpenCode skill indexes after changes land on main.'
fi
