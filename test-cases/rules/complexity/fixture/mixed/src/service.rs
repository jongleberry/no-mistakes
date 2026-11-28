pub fn check_access(a: bool, b: bool, c: bool) -> bool {
    if a && b {
        return c;
    }
    a || c
}

// no-mistakes-disable-next-line complexity
pub fn suppressed_rust(a: bool, b: bool, c: bool, d: bool) -> bool {
    a && b && c && d
}
