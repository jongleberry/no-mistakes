fn load(id: Option<u32>) {
    let _row = id.map(|id| example::store::read_row(id));
}

fn each(items: &[u32]) {
    items.iter().map(|id| example::store::read_row(*id)).count();
}
