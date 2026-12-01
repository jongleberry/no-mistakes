defmodule Mail.Publish do
  def publish(client, payload) do
    "#{:brod.produce_sync(client, "elixir.interpolation", 0, "", payload)}"
  end
end
