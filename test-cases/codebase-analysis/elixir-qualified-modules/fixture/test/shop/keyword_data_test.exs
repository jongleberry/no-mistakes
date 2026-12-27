defmodule Shop.KeywordDataTest do
  use ExUnit.Case
  alias Other, as: Store

  test "a do key passed as data keeps the surrounding scope" do
    inspect([do: (
      alias Shop, as: Store
    )])
    assert Store.Price.of(1) == 1
  end
end
