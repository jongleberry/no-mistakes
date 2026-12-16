def cancel_order(order)
  id = order.id
  amount = order.amount
  if id == 0 || amount < 0
    raise ArgumentError, "x# no-mistakes-disable-line duplication"
  end
  amount
end
