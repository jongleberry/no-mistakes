fn fetch(item: Row) {
    example::store::read_row(item);
}

fn load(items: Vec<Row>) {
    let fetch = |item: Row| {};
    for item in items {
        fetch(item);
    }
}
