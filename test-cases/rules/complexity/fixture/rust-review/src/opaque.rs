fn opaque(candidate: Option<bool>) {
    let _matched = matches!(candidate, Some(flag) if flag);
}

macro_rules! identity {
    ($value:expr) => { $value };
}

fn understood(ready: bool, count: usize) {
    let _items = vec![0; count];
    if ready {}
}
