defmodule EnumPredicateArity do
  def load(items, groups, handler) do
    Enum.any?(items)
    Enum.all?(example.store.read_row(:once))
    items |> Enum.any?()
    items |> Enum.all?()

    for group <- groups do
      Enum.any?(group)
      group |> Enum.all?()
    end

    Enum.any?(items, fn item -> example.store.read_row(item) end)
    items |> Enum.all?(&example.store.read_row/1)
    items |> Enum.any?(handler)
  end
end
