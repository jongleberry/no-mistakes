def load(items, parameter)
  local = 1
  for item in items
    refresh
    item
    local
    parameter
  end
  items.each do |entry|
    refresh
    entry
    local
  end
end

def value_context(items)
  for item in items
    result = refresh + item
  end
end

def refresh
  example.store.read_row(0)
end
