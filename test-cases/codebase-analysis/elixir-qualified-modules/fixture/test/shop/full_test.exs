defmodule Shop.FullTest do
  use ExUnit.Case
  test "a", do: assert Shop.Price.of(1) == 1
end
