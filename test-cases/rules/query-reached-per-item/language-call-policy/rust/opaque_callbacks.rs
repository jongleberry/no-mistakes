fn load(items: &[Row], handlers: &[fn(Row)]) {
    items.iter().for_each(save_row);
    items.iter().for_each(select_callback());
    for item in items {
        (handlers[item.index])(item);
    }
}
