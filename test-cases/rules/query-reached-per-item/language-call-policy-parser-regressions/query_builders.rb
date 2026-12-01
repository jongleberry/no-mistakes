def load(items)
  User.where(active: true)
  User.select(:id)
  items.each { |item| example.store.read_row(item) }
end
