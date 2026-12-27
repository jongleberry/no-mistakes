defmodule Shop.ValueTest do
  use ExUnit.Case
  alias Shop
  test "module value", do: assert apply(Shop.Price, :of, [1]) == 1
end
