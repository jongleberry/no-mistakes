refund_order() {
  local id="$1"
  local amount="$2"
  cat <<EOF
# no-mistakes-disable-line duplication
order $id $amount
EOF
  if [ "$id" = 0 ]; then
    echo "Invalid payment"
    return 1
  fi
}
