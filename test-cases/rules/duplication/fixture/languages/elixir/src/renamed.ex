defmodule Renamed do
  def refund_order(refund) do
    key = refund.id
    total = refund.amount
    if key == 0 or total < 0 do
      raise ArgumentError, "Invalid payment"
    end
    total
  end
end
