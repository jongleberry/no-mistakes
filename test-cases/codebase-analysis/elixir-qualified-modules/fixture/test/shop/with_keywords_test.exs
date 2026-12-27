defmodule Shop.WithKeywordsTest do
  use ExUnit.Case
  alias Shop

  test "a keyword else does not see the generator binding" do
    with _binding = (alias Other.Shop), true <- false,
      [do: :ok, else: (false -> assert Shop.Price.of(3) == 3)]
  end
end
