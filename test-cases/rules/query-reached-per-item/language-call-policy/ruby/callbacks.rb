def callbacks(items)
  items.map { |item| example.store.read_row(item) }
end
