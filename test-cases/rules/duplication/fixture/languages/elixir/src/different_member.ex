defmodule DifferentMember do
  def audit_order(order) do
    id = order.code
    amount = order.balance
    if id == 0 or amount < 0 do
      raise ArgumentError, "Invalid payment"
    end
    amount
  end
end
