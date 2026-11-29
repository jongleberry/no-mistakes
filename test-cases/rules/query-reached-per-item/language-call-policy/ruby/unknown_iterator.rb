def load(items)
  items.collect { |item| example.store.read_row(item) }
  items.custom(&callback)
end
