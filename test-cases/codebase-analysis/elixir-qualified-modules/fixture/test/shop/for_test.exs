defmodule Shop.ForTest do
  use ExUnit.Case
  alias Shop

  test "for bindings end with the expression" do
    for _ <- [1], _binding = (alias Other.Shop), do: assert(Shop.Price.of(1) == 1)

    assert Shop.Price.of(2) == 2
  end
end
