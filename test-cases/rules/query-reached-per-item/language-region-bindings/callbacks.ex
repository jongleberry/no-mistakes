defmodule CallbackCoverage do
  def load({rows, extra}) when is_list(rows) do
    for group <- rows, row <- group, do: example.store.read_row(row)
    Enum.reduce_while(extra, 0, fn item, count ->
      example.store.read_row(item)
      {:cont, count + 1}
    end)
  end
end
