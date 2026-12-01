defmodule KeywordComprehension do
  def load(items) do
    for item <- items, do: example.store.read_row(item)
    example.store.read_row(items)
  end
end
