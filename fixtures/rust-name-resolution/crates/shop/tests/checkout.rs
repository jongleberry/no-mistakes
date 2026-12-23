use shop::catalog::Item;

#[test]
fn builds_an_item() {
    let _ = Item::new("tea");
    let _ = shop::sku!("tea");
}
