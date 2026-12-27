defmodule Shop.KeywordTest do
  use ExUnit.Case
  alias Other, as: Store

  test "an ordinary keyword value does not start a new scope" do
    _options = [binding: (
      alias Shop, as: Store
    )]
    assert Store.Price.of(1) == 1
  end
end
