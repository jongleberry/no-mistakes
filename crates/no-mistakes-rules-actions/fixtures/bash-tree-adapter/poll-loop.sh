while true; do
  cat <(gh run view 23)
  sleep 1
done
while true; do
  echo '$(gh run view 23)'
  sleep 1
done
for item in $(gh run view 23); do sleep 1; done
for ((i=$(gh run view 23); i<5; i++)); do sleep 1; done
for item in a b; do gh run view 23; sleep 1; done
