defmodule Ink.OneTest do
  use ExUnit.Case
  import Ink.Tint
  test "one", do: assert(id() == 1)
end
