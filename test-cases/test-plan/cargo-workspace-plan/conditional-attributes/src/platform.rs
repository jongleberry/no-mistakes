#[cfg_attr(unix, test)]
#[cfg_attr(not(unix), allow(dead_code))]
fn has_a_process() {
    assert!(std::process::id() > 0);
}
