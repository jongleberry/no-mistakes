pub fn ctl() {}

#[cfg_attr(unix, allow(dead_code), cfg_attr(debug_assertions, cfg(test)))]
enum M {
    Light,
    Dark,
}

fn m() {
    use self::M::*;
    let _ = Light;
    let _ = Dark;
}
