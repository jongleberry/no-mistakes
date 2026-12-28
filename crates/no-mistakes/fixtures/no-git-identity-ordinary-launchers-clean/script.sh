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
flock /tmp/nm-review.lock ssh host 'git config core.hooksPath .githooks'
nice ssh host 'git config core.hooksPath .githooks'
stdbuf -oL ssh host 'git config core.hooksPath .githooks'
kubectl -n prod exec pod -- ssh host 'git config core.hooksPath .githooks'
flock /tmp/nm-review.lock su -c 'git config core.hooksPath .githooks' builder
nice eval 'git config core.hooksPath .githooks'
stdbuf -oL git submodule foreach 'git config core.hooksPath .githooks'
echo ssh host 'git config user.name bot'
printf '%s\n' ssh host 'git config user.email bot'
python3 -c 'import sys' ssh host 'git config user.name bot'
sh -c ':' ssh host 'git config user.email bot'
sshpass -p x ssh host <<'EOF'
git config core.hooksPath .githooks
EOF
docker run --rm -v "$PWD:/work" alpine sh -c 'git config core.hooksPath .githooks'
docker run --rm "$IMAGE" sh -c 'git config core.hooksPath .githooks'
docker exec -e "TOKEN=$TOKEN" node sh -c 'git config core.hooksPath .githooks'
docker compose exec node sh -c 'git config core.hooksPath .githooks'
docker compose exec -u node web sh -c 'git config core.hooksPath .githooks'
docker compose run --rm -v "$PWD:/work" node sh -c 'git config core.hooksPath .githooks'
find . -name python -exec sh -c 'git config core.hooksPath .githooks' \;
xargs -r sh -c 'git config core.hooksPath .githooks' sh < input.txt
env SHELL=/bin/bash sh -c 'git config core.hooksPath .githooks'
retry env SHELL=/bin/bash sh -c 'git config core.hooksPath .githooks'
timeout 5 sh -c 'git config core.hooksPath .githooks'
sudo -u node sh -c 'git config core.hooksPath .githooks'
docker run --rm -v $PWD:/work alpine sh -c 'git config core.hooksPath .githooks'
docker run --rm $IMAGE sh -c 'git config core.hooksPath .githooks'
SHELL=/bin/bash sh -c 'git config core.hooksPath .githooks'
