#!/usr/bin/env bash
# Static analyzer input only; never execute this fixture. Each command below runs.
echo "Configuring git" && git config --global user.email bot@example.com
echo "Configuring git"; git config --global user.name bot
echo "Configuring git" || git config user.name bot
printf 'x\n' | git config user.name bot
echo "$(git config user.name bot)"
echo "`git config user.name bot`"
true && sudo git config user.name bot
retry 3 /usr/bin/git config user.name bot
git -C $ROOT config user.name bot
xargs -I{} git config user.email {}
NAMES=(git config user.name bot)
# Escaped quotes must not hide the command between them.
echo \"
git config user.name bot
echo \"
echo "say \"hello\""; git config user.name bot
# Quoted text that a shell runs.
bash -c 'git config user.name bot'
sudo sh -euc "git config user.email '$EMAIL'"
bash -o pipefail -lc 'echo ok && git config user.name bot'
docker exec builder sh -c 'git config user.name bot'
eval "git config user.name bot"
trap 'git config user.name bot' EXIT
su -c "git config user.name bot" builder
su - builder -c "git config user.name bot"
ssh -p 22 builder@example.com "git config user.name bot"
ssh builder@example.com sudo git config user.name bot
git submodule foreach --recursive 'git config user.name bot'
echo "git config user.name bot" | sh
bash <<<"git config user.name bot"
bash <<'EOF'
git config user.name bot
EOF
cat <<'EOF' | sudo bash
git config user.name bot
EOF
ssh builder@example.com <<EOF
git config user.name bot
EOF
cat <<EOF
Current: $(git config user.name bot)
EOF
$'git' config user.name bot
bash -c -- 'git config user.name bot'
su --command='git config user.name bot' builder
su builder --command "git config user.name bot"
diff <(git config user.name bot) names
echo 'git config user.name bot' | ssh builder@example.com
. /dev/stdin <<'EOF'
git config user.name bot
EOF
setup() {
  if true; then
    git config user.name bot
  fi
}
