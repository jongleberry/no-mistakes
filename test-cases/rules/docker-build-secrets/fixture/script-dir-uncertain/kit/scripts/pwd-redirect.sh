dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd >/dev/null)"
cd "$dir/.."
bash pack.sh
