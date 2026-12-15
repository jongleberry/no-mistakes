#!/usr/bin/env bash
send_order() {
  local order_id="$1"
  local amount="$2"
  if [[ "$order_id" == "0" || "$amount" -lt 0 ]]; then
    echo "Invalid payment" >&2
    return 1
  fi
  printf "%s\n" "$amount"
}
