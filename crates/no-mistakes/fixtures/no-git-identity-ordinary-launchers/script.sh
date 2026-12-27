retry 3 bash -c 'git config user.name bot'
find . -exec sh -c 'git config user.email bot' \;
docker compose exec web bash -c 'git config user.name bot'
kubectl exec pod -- sh -c 'git config user.email bot'
git -C repo submodule foreach 'git config user.name bot'
retry 3 eval 'git config user.name bot'
retry 3 trap 'git config user.name bot' EXIT
find . -exec su -c 'git config user.email bot' builder \;
retry 3 runuser -c 'git config user.name bot' builder
retry 3 flock lock -c 'git config user.email bot'
retry 3 script -q -c 'git config user.name bot' /dev/null
retry 2 vagrant ssh -c 'git config user.email bot'
sshpass -p x ssh host 'git config user.name bot'
retry 3 git submodule foreach 'git config user.email bot'
flock /tmp/nm-review.lock ssh host 'git config user.name bot'
nice ssh host 'git config user.email bot'
stdbuf -oL ssh host 'git config user.name bot'
kubectl -n prod exec pod -- ssh host 'git config user.email bot'
flock /tmp/nm-review.lock su -c 'git config user.name bot' builder
nice eval 'git config user.email bot'
stdbuf -oL git submodule foreach 'git config user.name bot'
sshpass -p x ssh host <<'EOF'
git config user.name bot
EOF
docker run --rm -v "$PWD:/work" alpine sh -c 'git config user.name bot'
docker run --rm "$IMAGE" sh -c 'git config user.name bot'
docker exec -e "TOKEN=$TOKEN" node sh -c 'git config user.name bot'
docker compose exec node sh -c 'git config user.name bot'
docker compose exec -u node web sh -c 'git config user.name bot'
docker compose run --rm -v "$PWD:/work" node sh -c 'git config user.name bot'
find . -name python -exec sh -c 'git config user.name bot' \;
xargs -r sh -c 'git config user.name bot' sh < input.txt
env SHELL=/bin/bash sh -c 'git config user.name bot'
retry env SHELL=/bin/bash sh -c 'git config user.name bot'
timeout 5 sh -c 'git config user.name bot'
sudo -u node sh -c 'git config user.name bot'
docker run --rm -v $PWD:/work alpine sh -c 'git config user.name bot'
docker run --rm $IMAGE sh -c 'git config user.name bot'
SHELL=/bin/bash sh -c 'git config user.name bot'
