p# no-mistakes-disable-next-line duplication
def send_order(order)# no-mistakes-disable-line duplication: mirrored fixture
  id = order.id
  amount = order.amount
  if id == 0 || amount < 0
    raise ArgumentError, "Invalid payment"
  end
  amount
end
