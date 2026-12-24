defmodule Shop.CartTest do
  use ExUnit.Case

  alias Shop.CartFactory

  test "cart" do
    assert CartFactory.make() == []
  end
end
