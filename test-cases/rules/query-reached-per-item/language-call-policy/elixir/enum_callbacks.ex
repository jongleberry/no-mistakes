defmodule Callbacks do
  def load(items) do
    Enum.each(items, fn item -> example.store.read_row(item) end)
    items |> Enum.map(fn item -> example.store.read_row(item) end)
    Enum.reduce(items, [], fn item, acc -> [example.store.read_row(item) | acc] end)
    Enum.flat_map(items, &example.store.read_row(&1))
    Enum.filter(items, &example.store.read_row/1)
    Enum.reduce(items, fn -> example.store.read_row("initial") end, fn item, acc ->
      example.store.read_row(item)
      acc
    end)
    unknown(fn item -> example.store.read_row(item) end)
  end
end
