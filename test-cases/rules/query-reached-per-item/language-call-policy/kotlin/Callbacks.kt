fun load(items: List<String>) {
    items.map { item -> example.store.read_row(item) }
}
