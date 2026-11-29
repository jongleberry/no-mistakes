class Callbacks {
    static void Load(string[] items) {
        var rows = items.Select(item => example.store.read_row(item));
    }
}
