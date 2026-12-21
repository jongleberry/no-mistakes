#[test]
fn uses_exports() {
    let _ = (edge_item_macro::generated(), edge_item_macro::visible());
}
