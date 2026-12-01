fn save(item: Row) {}

fn load(items: Vec<Row>) {
    items.retain(|item| example::store::read_row(item));
    items.custom(save);
}
