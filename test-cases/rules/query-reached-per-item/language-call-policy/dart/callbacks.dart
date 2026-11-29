void load(List<String> items) {
    items.map((item) => example.store.read_row(item)).toList();
}
