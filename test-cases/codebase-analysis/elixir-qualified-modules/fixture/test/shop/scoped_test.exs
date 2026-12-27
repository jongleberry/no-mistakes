defmodule Shop.ScopedTest do
  use ExUnit.Case

  test "a local alias changes the receiver" do
    alias Other.Shop
    assert Shop.Price.of(1) == 1
  end

  test "the alias ends with the test" do
    assert Shop.Price.of(2) == 2
  end
end
