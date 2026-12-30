defmodule NestedDemo.ValueTest do
  use ExUnit.Case

  test "label" do
    assert NestedDemo.Value.label() == "ready"
  end
end
