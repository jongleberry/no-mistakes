# Records the scanner-bound Ruby gap until tree-sitter replaces the block scanner:
# paren-free bare helper calls (`fetch item`) and inline block paren-free calls
# (`items.each { |item| example.store.read_row item }`) pass silently today.
def fetch(item)
  example.store.read_row(item)
end

def load(items)
  for item in items do
    fetch item
  end
  items.each { |item| example.store.read_row item }
end
