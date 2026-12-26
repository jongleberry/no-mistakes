// libtest expects the module path without the crate prefix for --exact.
fn helper_filter(module: &str, name: &str) -> String {
    let path = module.split_once("::").map_or(module, |(_, rest)| rest);
    format!("{path}::{name}")
}

mod tests;
