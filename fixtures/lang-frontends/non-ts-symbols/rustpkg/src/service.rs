use crate::greeter::format_greeting;

pub fn greet_user(name: &str) -> String {
    format_greeting(name)
}
