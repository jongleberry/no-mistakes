pub fn first(flag: bool) -> Option<&'static str> {
    if flag {
        return None;
    }
    Some("broken")
}
