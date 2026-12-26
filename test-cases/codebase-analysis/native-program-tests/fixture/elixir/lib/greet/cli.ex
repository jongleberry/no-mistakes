defmodule Greet.CLI do
  alias Greet.Greeting

  def main(_args), do: IO.puts(Greeting.text())
end
