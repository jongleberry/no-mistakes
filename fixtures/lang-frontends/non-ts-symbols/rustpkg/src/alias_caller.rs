use crate::alias_api::greet;

pub fn call_alias(name: &str) -> String {
    greet(name)
}
