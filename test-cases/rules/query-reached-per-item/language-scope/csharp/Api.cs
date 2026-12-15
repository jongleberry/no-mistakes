class Api {
    static void Clean() {} static void Other() { example.store.read_row(1); }
    static void Run() {
        do {
            var raw = """example.store.read_row(0)""";
            Clean(); Other();
        } while (ready);
    }
}
