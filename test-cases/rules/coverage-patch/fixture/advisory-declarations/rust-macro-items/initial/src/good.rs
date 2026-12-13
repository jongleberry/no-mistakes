pub fn healthy(flag: bool) -> Option<&'static str> {
    if flag {
        return None;
    }
    Some("good")
}
