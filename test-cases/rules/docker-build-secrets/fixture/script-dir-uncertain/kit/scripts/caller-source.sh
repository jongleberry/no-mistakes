dir="$(cd "$(dirname "${BASH_SOURCE[1]}")" && pwd)"
cd "$dir/.."
bash pack.sh
