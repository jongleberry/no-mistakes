defmodule Greet.GreetingTest do
  use ExUnit.Case
  alias Greet.Greeting

  test "text", do: assert(Greeting.text() == "hello")
end
