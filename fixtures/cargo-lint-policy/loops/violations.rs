pub fn visit(mut items: Vec<String>) {
    for item in items.iter_mut() {
        item.push('x');
    }
    for item in items.iter() {
        assert!(!item.is_empty());
    }
    for item in items.into_iter() {
        drop(item);
    }
}
