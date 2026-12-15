#!/usr/bin/env bash
audit_order() {
  local order_id="$1"
  local amount="$2"
  if [[ "$order_id" == "0" || "$amount" -lt 0 ]]; then
    logger "Invalid payment" >&2
    return 1
  fi
  cat "$amount"
}
