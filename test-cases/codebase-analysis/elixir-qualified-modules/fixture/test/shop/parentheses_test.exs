defmodule Shop.ParenthesesTest do
  use ExUnit.Case
  alias Shop

  test "parentheses preserve a local alias" do
    (
      alias Other, as: Shop
    )
    assert Shop.Price.of(1) == 1
  end
end
