defmodule Shop.RootAliasTest do
  use ExUnit.Case
  alias Elixir.Shop, as: Catalog
  test "explicit root in a prefix alias", do: assert Catalog.Price.of(1) == 1
end
