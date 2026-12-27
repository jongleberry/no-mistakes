defmodule Shop.AbsoluteTest do
  use ExUnit.Case
  alias Other.Shop
  test "explicit root bypasses local alias", do: assert Elixir.Shop.Price.of(1) == 1
end
