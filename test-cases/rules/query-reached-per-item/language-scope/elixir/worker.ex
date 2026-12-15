defmodule Worker do
  def run(items) do
    for item <- items do
      if item, do: example.store.read_row(item)
    end
    example.store.read_row(1)
  end
end
