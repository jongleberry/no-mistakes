#[cfg(unix)]
pub fn platform_path(flag: bool) -> Option<&'static str> {
    if flag {
        return None;
    }
    Some("unix")
}
