# no-mistakes-disable-file duplication: intentionally mirrored fixture
def send_order(order)
  id = order.id
  amount = order.amount
  if id == 0 || amount < 0
    raise ArgumentError, "Invalid payment"
  end
  amount
end
