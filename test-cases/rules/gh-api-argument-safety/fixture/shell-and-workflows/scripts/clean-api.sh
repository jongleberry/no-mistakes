#!/usr/bin/env bash
set -euo pipefail
gh api 'repos/a/b/issues?page=2'
gh api 'repos/a/b/issues*'
gh api 'repos/a/b/issues[0]'
gh api 'repos/a/b/issues&per_page=100'
gh api "repos/a/b/issues?page=2"
gh api "repos/a/b/issues*"
gh api "repos/a/b/issues[0]"
gh api "repos/a/b/issues&per_page=100"
gh api $'repos/a/b/issues?page=2'
gh api repos/a/b/issues\?page=2
gh api repos/a/b/issues\*
gh api repos/a/b/issues\[0\]
gh api repos/a/b/issues\&per_page=100
gh api "$ENDPOINT"
gh api "repos/${OWNER}/issues"
gh api "$(echo repos/a/b/issues)"
gh api -X GET repos/a/b/issues -f page=2
gh api -X GET repos/a/b/issues -F page=2
gh api --method GET repos/a/b/issues --field page=2
gh api --method=GET repos/a/b/issues --raw-field=page=2
gh api -XGET repos/a/b/issues -Fpage=2
gh api --input payload.json -X POST repos/a/b/issues
gh api graphql -f query='query { viewer { login } }'
gh api repos/a/b/issues &
gh api repos/a/b/issues && echo ok
env -u FOO GH_HOST=example.com gh api "repos/a/b/issues?page=2"
GH_HOST=example.com gh api "repos/a/b/issues?page=2"
command gh api "repos/a/b/issues?page=2"
exec gh api "repos/a/b/issues?page=2"
time gh api "repos/a/b/issues?page=2"
echo $(gh api "repos/a/b/issues?page=2")
gh api "repos/a/b/issues?page=2" | jq .
cat <<'EOF'
gh api repos/a/b/issues?page=2
gh api repos/a/b/issues -F page=2
EOF
gh pr list --limit 5
curl https://api.example.com/issues?page=2
