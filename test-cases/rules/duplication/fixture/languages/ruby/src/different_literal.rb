def cancel_order(order)
  id = order.id
  amount = order.amount
  if id == 99 || amount < 10
    raise ArgumentError, "Invalid refund"
  end
  amount
end
