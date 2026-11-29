fn opaque(candidate: Option<bool>) {
    let _matched = matches!(candidate, Some(flag) if flag); // no-mistakes-disable-line complexity
}

macro_rules! identity {
    ($value:expr) => { $value };
}

fn understood(ready: bool, count: usize) {
    let _items = vec![0; count];
    if ready {}
}

fn opaque_again(candidate: Option<bool>) {
    let _matched = matches!(candidate, Some(flag) if flag);
}
