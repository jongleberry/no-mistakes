#!/usr/bin/env bash
# Static analyzer input only; never execute this fixture. A shell reads each body.
ssh deploy@example.com "sudo bash -s" <<'EOF'
git config --global user.email bot@example.com
EOF
ssh deploy@example.com "cd /srv/app && bash -s" <<'EOF'
git config user.name bot
EOF
sudo -u deploy -i <<'EOF'
git config user.name bot
EOF
sudo -s <<'EOF'
git config user.name bot
EOF
sudo -iu deploy <<'EOF'
git config user.name bot
EOF
bash -s -- release <<'EOF'
git config user.name bot
EOF
bash "$FLAGS" <<'EOF'
git config user.name bot
EOF
vagrant ssh -c "git config --global user.name bot"
# A filter that is not shell must not hide the rest of the file.
yq eval '.a | select(.b == "c")' file.yml
echo "Configuring git" && git config --global user.email bot@example.com
# A nested script that does not parse is matched as text.
bash -c 'git config user.name bot; if'
# Options in a variable or a cluster must not hide the host.
ssh $SSH_OPTS "$DEPLOY_HOST" <<'EOF'
git config --global user.email bot@example.com
EOF
ssh "${SSH_OPTS[@]}" "$DEPLOY_HOST" <<'EOF'
git config --global user.email bot@example.com
EOF
ssh -qi "$KEY" "$DEPLOY_HOST" <<'EOF'
git config --global user.email bot@example.com
EOF
ssh $SSH_OPTS -p "$PORT" "$DEPLOY_HOST" <<'EOF'
git config --global user.email bot@example.com
EOF
ssh $SSH_OPTS $EXTRA_OPTS "$DEPLOY_HOST" <<'EOF'
git config --global user.email bot@example.com
EOF
# The value of a long option is not the command.
sudo --user deploy -s <<'EOF'
git config user.name bot
EOF
