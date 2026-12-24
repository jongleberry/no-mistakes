defmodule Billing.InvoiceTest do
  use ExUnit.Case

  alias Shop.CartFactory

  test "invoice" do
    assert Enum.empty?(CartFactory.make())
  end
end
