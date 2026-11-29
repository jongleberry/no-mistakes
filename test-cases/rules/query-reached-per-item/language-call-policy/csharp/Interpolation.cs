class Interpolation {
    static void Load(string[] items) {
        foreach (var item in items) {
            var value = @$"{example.store.read_row(item)}";
        }
    }
}
