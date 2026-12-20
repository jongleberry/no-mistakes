use crate::greeter::{api, format_greeting, Greeter};

pub fn greet_user(name: &str) -> String {
    let _g = Greeter::new();
    let _s = api::serve();
    format_greeting(name)
}
