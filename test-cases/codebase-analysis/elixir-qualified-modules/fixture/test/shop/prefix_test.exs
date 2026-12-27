defmodule Shop.PrefixTest do
  use ExUnit.Case
  alias Shop
  test "prefix", do: assert Shop.Price.of(1) == 1
end
