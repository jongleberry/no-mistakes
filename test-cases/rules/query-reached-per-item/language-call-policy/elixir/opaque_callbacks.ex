defmodule OpaqueCallbacks do
  def load(items, callback) do
    Enum.each(items, callback)
  end
end
