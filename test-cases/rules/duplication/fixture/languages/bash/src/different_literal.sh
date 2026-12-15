#!/usr/bin/env bash
cancel_order() {
  local order_id="$1"
  local amount="$2"
  if [[ "$order_id" == "99" || "$amount" -lt 10 ]]; then
    echo "Invalid refund" >&2
    return 1
  fi
  printf "%s\n" "$amount"
}
