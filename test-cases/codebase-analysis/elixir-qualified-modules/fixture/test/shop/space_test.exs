defmodule Shop.SpaceTest do
  use ExUnit.Case
  alias Shop
  test "space after dot", do: assert Shop. Price.of(1) == 1
end
