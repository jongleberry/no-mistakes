retry 3 bash -c 'git config core.hooksPath .githooks'
find . -exec sh -c 'git config core.hooksPath .githooks' \;
docker compose exec web bash -c 'git config core.hooksPath .githooks'
kubectl exec pod -- sh -c 'git config core.hooksPath .githooks'
git -C repo submodule foreach 'git config core.hooksPath .githooks'
retry 3 eval 'git config core.hooksPath .githooks'
retry 3 trap 'git config core.hooksPath .githooks' EXIT
find . -exec su -c 'git config core.hooksPath .githooks' builder \;
retry 3 runuser -c 'git config core.hooksPath .githooks' builder
retry 3 flock lock -c 'git config core.hooksPath .githooks'
retry 3 script -q -c 'git config core.hooksPath .githooks' /dev/null
retry 2 vagrant ssh -c 'git config core.hooksPath .githooks'
sshpass -p x ssh host 'git config core.hooksPath .githooks'
retry 3 git submodule foreach 'git config core.hooksPath .githooks'
sshpass -p x ssh host <<'EOF'
git config core.hooksPath .githooks
EOF
