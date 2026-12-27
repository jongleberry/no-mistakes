defmodule Shop.OtherTest do
  use ExUnit.Case
  # Shop.Price.of(1)
  test "other" do
    assert Other.Price.of(1) == 1
    assert "Shop.Price.of(1)" == ~S|Shop.Price.of(1)|
  end
end
