defmodule Shop.WithTest do
  use ExUnit.Case
  alias Shop

  test "with bindings end with the expression" do
    with true <- true, _binding = (alias Other.Shop) do
      assert Shop.Price.of(1) == 1
    end

    assert Shop.Price.of(2) == 2
  end
end
