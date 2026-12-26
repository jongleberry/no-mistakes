while true; do
  cat <(gh run view 23)
  sleep 1
done
while true; do
  echo '$(gh run view 23)'
  sleep 1
done
