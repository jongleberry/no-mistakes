# Records the scanner-bound Elixir gap until tree-sitter replaces the block scanner:
# paren-free bare helper calls (`fetch item`) inside a loop pass silently today.
defmodule Worker do
  def fetch(item) do
    example.store.read_row(item)
  end

  def load(items) do
    for item <- items do
      fetch item
    end
  end
end
