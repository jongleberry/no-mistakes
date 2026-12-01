fn load(items: &[&str]) {
    for item in items {
        example::store::client::query(item);
        example::store::client::write_row(item);
    }
}
