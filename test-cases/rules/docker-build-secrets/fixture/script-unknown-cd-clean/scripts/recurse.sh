here="$(cd "$(dirname "$0")" && pwd)"
if [ $# = 0 ]; then
  cd app && bash "$here/recurse.sh" app
fi
