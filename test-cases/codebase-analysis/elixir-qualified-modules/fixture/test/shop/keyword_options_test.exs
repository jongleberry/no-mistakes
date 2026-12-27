defmodule Shop.KeywordOptionsTest do
  use ExUnit.Case
  alias Shop, [as: Store]
  test "alias options in a keyword list", do: assert Store.Price.of(1) == 1
end
