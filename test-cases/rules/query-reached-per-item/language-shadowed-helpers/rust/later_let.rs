fn fetch(item: Row) {
    example::store::read_row(item);
}

fn load(items: Vec<Row>) {
    for item in items.clone() {
        fetch(item);
    }
    let fetch = |item: Row| {};
    for item in items {
        fetch(item);
    }
}
