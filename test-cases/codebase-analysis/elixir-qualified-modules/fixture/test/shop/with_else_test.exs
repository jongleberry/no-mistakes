defmodule Shop.WithElseTest do
  use ExUnit.Case
  alias Shop

  test "with generators do not bind the else branch" do
    with _binding = (alias Other.Shop), true <- false do
      :ok
    else
      false -> assert Shop.Price.of(3) == 3
    end
  end
end
