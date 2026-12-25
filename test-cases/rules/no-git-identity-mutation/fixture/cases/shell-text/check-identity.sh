#!/usr/bin/env bash
# Static analyzer input only; never execute this fixture. Nothing below writes.
set -euo pipefail
die() { echo "$1" >&2; exit 1; }
git config user.email >/dev/null || die "Run: git config --global user.email you@example.com"
git config user.name 2>/dev/null || die 'Run: git config --global user.name you'
log "git config user.name bot"
git commit -m "git config user.name bot"
MESSAGE="git config user.name bot"
bash deploy.sh "git config user.name bot"
echo git config user.name bot
echo "Run \"git config user.name you\""
echo \"
echo "git config user.name bot"
echo \"
cat <<'EOF'
To change it later:
  git config --global user.name "Your Name"
  $(git config user.name bot)
EOF
cat <<EOF >&2
  git config --global user.email you@example.com
EOF
git config --get user.name && echo "git config user.name bot"
bash -c 'echo "git config user.name bot"'
ssh builder@example.com 'echo "git config user.name bot"'
# git config user.name bot
node -e "console.log(1)" # git('config', 'user.name', 'bot')
echo "git('config', 'user.name', 'bot')"
