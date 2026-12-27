defmodule Shop.RootRenameTest do
  use ExUnit.Case
  alias Shop, as: Elixir.Store

  test "an explicitly rooted alias name" do
    assert Store.Price.of(1) == 1
  end
end
