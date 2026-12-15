defmodule Original do
  def send_order(order) do
    id = order.id
    amount = order.amount
    if id == 0 or amount < 0 do
      raise ArgumentError, "Invalid payment"
    end
    amount
  end
end
