use crate::target::broken_target;

pub fn broken_helper(name: &str) -> String {
    let _literal = "string_only_malformed";
    let _ = broken_target(name);
    if true {
}

macro_rules! broken_macro {
    () => {};
}
