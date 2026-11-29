func load(items: [String]) {
    _ = items.map { item in example.store.read_row(item) }
}
