dir="$(cd -P "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null && pwd -P)"
cd -- "$dir/.."
bash clean-pack.sh
