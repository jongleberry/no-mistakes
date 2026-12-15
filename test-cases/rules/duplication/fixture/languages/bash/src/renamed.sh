#!/usr/bin/env bash
refund_order() {
  local refund_key="$1"
  local total="$2"
  if [[ "$refund_key" == "0" || "$total" -lt 0 ]]; then
    echo "Invalid payment" >&2
    return 1
  fi
  printf "%s\n" "$total"
}
