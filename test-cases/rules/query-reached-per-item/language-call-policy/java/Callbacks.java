class Callbacks {
    static void load(java.util.List<String> items) {
        items.stream().map(item -> example.store.read_row(item)).toList();
    }
}
