pub fn visit(mut items: Vec<String>) {
    for item in &mut items {
        item.push('x');
    }
    for item in &items {
        assert!(!item.is_empty());
    }
    for item in items {
        drop(item);
    }
}
