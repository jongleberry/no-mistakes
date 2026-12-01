defmodule OpaqueCallbacks do
  def load(items, callback) do
    Enum.each(items, callback)
    Enum.each(items, build_callback(fn item -> example.store.read_row(item) end))
  end
end
