#!/usr/bin/env bash
set -euo pipefail

# Forest order puts parents first. Avoid printing arguments (filters can be
# enormous and unrelated service commands may contain credentials).
tree=$(NEXTEST_ROOT_PID="$1" ps -eo pid=,ppid=,stat=,wchan:32=,comm= --forest |
  awk -v root="$1" '$1 == root || seen[$2] { seen[$1]=1; print }')
if [[ -z "$tree" ]]; then
  echo "nextest process tree unavailable" >&2
  exit 1
fi
echo "PID PPID STAT WCHAN COMMAND"
echo "$tree"
while read -r pid _; do
  echo "Thread stacks for PID $pid"
  # Hosted Linux restricts sibling ptrace. Never load debugger scripts from
  # the checkout or print frame arguments.
  sudo -n timeout -k 1s 5s gdb -nx -batch -iex 'set auto-load off' \
    -iex 'set debuginfod enabled off' -iex 'set print frame-arguments none' \
    -p "$pid" -ex 'thread apply all bt 24' || echo "Stacks unavailable for PID $pid" >&2
done <<< "$tree"
