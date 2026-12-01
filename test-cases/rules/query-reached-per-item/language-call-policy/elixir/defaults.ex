defmodule Defaults do
  def fetch(item, row \\ example.store.read_row(item)), do: row

  def load(items) do
    for item <- items do
      fetch(item)
    end
  end
end
