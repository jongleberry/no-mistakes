defmodule Shop.ChainedTest do
  use ExUnit.Case
  alias Shop, as: Store
  alias Store, as: Catalog

  test "a prefix alias names an existing alias" do
    assert Catalog.Price.of(1) == 1
  end
end
