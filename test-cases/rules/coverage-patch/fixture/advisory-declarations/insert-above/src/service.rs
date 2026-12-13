pub fn prelude() -> usize {
    1
}

pub fn first(flag: bool) -> Option<&'static str> {
    let check = |n: usize| n + 1;
    if flag && check(1) > 0 {
        return None;
    }
    Some("first")
}

pub fn second(flag: bool) -> Option<&'static str> {
    if flag {
        return None;
    }
    Some("second")
}
