here="$(cd "$(dirname "$0")" && pwd)"
cd "$(mktemp -d)"
source "$here/lib.sh"
cd /tmp/work
source "$here/lib.sh"
cd "$1"
bash "$here/lib.sh"
