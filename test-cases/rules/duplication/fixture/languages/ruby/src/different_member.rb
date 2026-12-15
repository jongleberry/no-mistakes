def audit_order(order)
  id = order.code
  amount = order.balance
  if id == 0 || amount < 0
    raise ArgumentError, "Invalid payment"
  end
  amount
end
