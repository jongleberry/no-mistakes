fn load(items: Vec<String>) {
    let _rows = items.iter().map(|item| example::store::read_row(item)).collect::<Vec<_>>();
    let _callback = items.iter().fold(
        || example::store::read_row("initial"),
        |saved, item| {
            example::store::read_row(item);
            saved
        },
    );
}
