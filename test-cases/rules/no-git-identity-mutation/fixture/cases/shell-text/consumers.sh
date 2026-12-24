#!/usr/bin/env bash
# Static analyzer input only; never execute this fixture. Nothing below writes,
# or the write is disabled on its own line.
bash post-comment.sh <<'EOF'
git config --global user.name "Your Name"
EOF
ssh deploy@example.com "cat > notes.txt" <<'EOF'
git config --global user.name "Your Name"
EOF
sudo -u deploy tee notes.txt <<'EOF'
git config --global user.name "Your Name"
EOF
ssh $SSH_OPTS "$DEPLOY_HOST" "cat > notes.txt" <<'EOF'
git config --global user.name "Your Name"
EOF
ssh "${SSH_OPTS[@]}" "$DEPLOY_HOST" "cat > notes.txt" <<'EOF'
git config --global user.name "Your Name"
EOF
ssh -qi "$KEY" "$DEPLOY_HOST" "cat > notes.txt" <<'EOF'
git config --global user.name "Your Name"
EOF
ssh $SSH_OPTS -p "$PORT" "$DEPLOY_HOST" "cat > notes.txt" <<'EOF'
git config --global user.name "Your Name"
EOF
ssh $SSH_OPTS $EXTRA_OPTS "$DEPLOY_HOST" "cat > notes.txt" <<'EOF'
git config --global user.name "Your Name"
EOF
ssh deploy@example.com <<EOF
cd \$HOME/é
# no-mistakes-disable-next-line no-git-identity-mutation
git config --global user.email bot@example.com
EOF
