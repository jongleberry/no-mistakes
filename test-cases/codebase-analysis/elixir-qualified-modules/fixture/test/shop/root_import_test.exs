defmodule Shop.RootImportTest do
  use ExUnit.Case
  alias Elixir.Shop.Price
  test "explicit root in an import", do: assert Price.of(1) == 1
end
