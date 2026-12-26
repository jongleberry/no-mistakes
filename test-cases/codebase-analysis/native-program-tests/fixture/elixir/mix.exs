defmodule Greet.MixProject do
  use Mix.Project

  def project, do: [app: :greet, version: "0.0.0", escript: [main_module: Greet.CLI]]
end
