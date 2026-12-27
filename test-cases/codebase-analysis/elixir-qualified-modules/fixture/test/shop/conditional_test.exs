defmodule Shop.ConditionalTest do
  use ExUnit.Case
  alias Shop
  test "branch alias" do
    if System.get_env("MODE") do
      alias Other.Shop
    else
      assert Shop.Price.of(2) == 2
    end
  end
end
