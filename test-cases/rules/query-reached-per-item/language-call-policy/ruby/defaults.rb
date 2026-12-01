def fetch(item, row = example.store.read_row(item))
  row
end

def load(items)
  for item in items
    fetch(item)
  end
end
