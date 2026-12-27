defmodule Shop.RedirectedTest do
  use ExUnit.Case
  alias Other.Shop, as: Catalog

  test "a prefix alias points to the nested module" do
    assert Catalog.Price.of(1) == 1
  end
end
