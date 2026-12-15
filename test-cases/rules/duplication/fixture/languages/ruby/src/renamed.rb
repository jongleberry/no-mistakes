def refund_order(refund)
  key = refund.id
  total = refund.amount
  if key == 0 || total < 0
    raise ArgumentError, "Invalid payment"
  end
  total
end
