def helper; example.store.read_row(); end
def run(items)
  for item in items.each do
    helper()
  end
  example.store.read_row()
end
