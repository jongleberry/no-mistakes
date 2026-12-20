use crate::alias_api::unrelated_greet;

pub fn call_unrelated(name: &str) -> String {
    unrelated_greet(name)
}
