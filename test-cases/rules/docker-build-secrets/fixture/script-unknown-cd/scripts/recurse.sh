here="$(cd "$(dirname "$0")" && pwd)"
if [ $# = 0 ]; then
  cd app && bash "$here/recurse.sh" app
else
  docker build --build-arg TOKEN=$NPM_TOKEN .
fi
