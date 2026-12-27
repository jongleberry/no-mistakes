defmodule Shop.KeywordBranchTest do
  use ExUnit.Case
  alias Shop

  test "a branch in an explicit keyword list has local scope" do
    if true, [do: (alias Other.Shop)]
    assert Shop.Price.of(1) == 1
  end
end
