fn fetch(item: Row) {
    example::store::read_row(item);
}

fn load(items: Vec<Row>) {
    struct fetch(Row);
    for item in items {
        let _ = fetch(item);
    }
}
