def load(items, handlers)
  items.map(&save_row)
  for item in items
    handlers[item].(item)
  end
end
