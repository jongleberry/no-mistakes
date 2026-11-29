fn fetch(item: Row) {}

fn load(items: Vec<Row>, callback: fn(Row)) {
    let fetch = callback;
    for item in items {
        fetch(item);
    }
}

struct Other;

impl Other {
    fn hidden(item: Row) {
        example::store::read_row(item);
    }
}

fn check(items: Vec<Row>) {
    for item in items {
        hidden(item);
    }
}
