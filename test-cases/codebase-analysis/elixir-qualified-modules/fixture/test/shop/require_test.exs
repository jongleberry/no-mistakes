defmodule Shop.RequireTest do
  use ExUnit.Case
  alias Shop
  require Shop, as: Store
  test "require can assign an alias", do: assert Store.Price.of(1) == 1
end
