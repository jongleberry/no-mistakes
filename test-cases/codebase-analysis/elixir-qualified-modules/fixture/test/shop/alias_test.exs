defmodule Shop.AliasTest do
  use ExUnit.Case
  alias Shop.Price
  test "a", do: assert Price.of(1) == 1
end
