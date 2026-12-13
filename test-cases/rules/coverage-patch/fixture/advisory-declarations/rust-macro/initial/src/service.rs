pub fn first(value: &str, flag: bool) -> Option<&'static str> {
    let _ = value;
    if flag {
        return None;
    }
    Some("first")
}

pub fn second(value: &str, flag: bool) -> Option<&'static str> {
    let _ = value;
    if flag {
        return None;
    }
    Some("second")
}
