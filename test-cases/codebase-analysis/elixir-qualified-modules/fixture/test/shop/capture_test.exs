defmodule Shop.CaptureTest do
  use ExUnit.Case
  test "capture", do: assert Enum.map([1], &Shop.Price.of/1) == [1]
end
