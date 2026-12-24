here="$(cd "$(dirname "$0")" && pwd)"
cd "$(mktemp -d)"
source "$here/lib.sh"
bash "$here/push.sh"
