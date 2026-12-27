retry 3 bash -c 'git config user.name bot'
find . -exec sh -c 'git config user.email bot' \;
docker compose exec web bash -c 'git config user.name bot'
kubectl exec pod -- sh -c 'git config user.email bot'
git -C repo submodule foreach 'git config user.name bot'
