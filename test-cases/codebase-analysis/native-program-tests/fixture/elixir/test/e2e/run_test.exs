defmodule RunTest do
  use ExUnit.Case

  test "prints the greeting" do
    assert {"hello\n", 0} = System.cmd("./greet", [])
  end
end
