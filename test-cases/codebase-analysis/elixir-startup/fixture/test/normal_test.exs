defmodule Ink.NormalTest do
  use ExUnit.Case
  import Ink.Blue
  test "normal", do: assert(is_integer(shade()))
end
