defmodule Shop.StructTest do
  use ExUnit.Case
  test "struct", do: assert %Shop.Price{}.value == nil
end
