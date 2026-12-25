dir="$(cd "$(dirname "$1")" && pwd)"
root="$(cd "$dir/.." && pwd)"
cd "$root"
bash pack.sh
