use std::sync::Arc as Shared;

#[test]
fn guard() {
    println!("{}", Shared::new(1));
}
