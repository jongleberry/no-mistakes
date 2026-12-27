defmodule Shop.GroupedScopeTest do
  use ExUnit.Case
  alias Other, as: Parent

  test "a group can extend a renamed prefix" do
    alias Parent.{Shop}
    assert Shop.Price.of(1) == 1
  end

  test "the grouped prefix stays in the first test" do
    assert Shop.Price.of(2) == 2
  end
end
