defmodule Shop.GroupedTest do
  use ExUnit.Case
  alias Other.{Price, Shop}

  test "each grouped alias has its own prefix" do
    assert Shop.Price.of(1) == Price.of(1)
  end
end
