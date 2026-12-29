Code.compile_file("lib/blue.ex")

defmodule Ink.TwoTest do
  use ExUnit.Case
  test "two", do: assert(2 == 2)
end
