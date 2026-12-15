defmodule DifferentLiteral do
  def cancel_order(order) do
    id = order.id
    amount = order.amount
    if id == 99 or amount < 10 do
      raise ArgumentError, "Invalid refund"
    end
    amount
  end
end
