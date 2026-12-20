pub mod sub;

pub struct Greeter;

pub enum GreetingStyle {
    Formal,
    Casual,
}

pub trait Formatter {
    fn format(&self) -> String;
}

pub type GreetingResult = String;

pub const DEFAULT_PREFIX: &str = "Hello";

pub static GLOBAL_COUNTER: usize = 0;

macro_rules! greeting_tag {
    () => {
        "tag"
    };
}

pub fn format_greeting(name: &str) -> String {
    format!("{DEFAULT_PREFIX}, {name}")
}

pub fn unused_greeting() -> String {
    String::new()
}

pub fn string_only_fn() -> &'static str {
    "never called"
}
