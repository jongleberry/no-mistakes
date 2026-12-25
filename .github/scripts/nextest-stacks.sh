#!/usr/bin/env bash
set -euo pipefail

root=$1
# Forest order puts parents first. Only nextest and its descendants are printed: the command
# line of an unrelated service may contain credentials.
tree=$(NEXTEST_ROOT_PID="$root" ps -eo pid=,ppid=,stat=,wchan:32=,comm= --forest |
  awk -v root="$root" '$1 == root || seen[$2] { seen[$1]=1; print }')
if [[ -z "$tree" ]]; then
  echo "nextest process tree unavailable" >&2
  exit 1
fi
echo "PID PPID STAT WCHAN COMMAND"
echo "$tree"
while read -r pid _; do
  arguments=$(tr '\0' ' ' 2>/dev/null < "/proc/$pid/cmdline") || arguments=
  # The filter of nextest itself names thousands of tests.
  if [[ "$pid" == "$root" ]]; then arguments=${arguments:0:300}; fi
  echo "Threads of PID $pid: ${arguments:-command line unavailable}"
  for task in "/proc/$pid/task/"*; do
    # Read what the kernel shows, because the runner image has no debugger. The system call and
    # the stack need root.
    sudo -n grep -H "" "$task/comm" "$task/wchan" "$task/syscall" "$task/stack" </dev/null ||
      echo "Thread state unavailable: $task" >&2
  done
done <<< "$tree"
