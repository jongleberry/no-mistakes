pub mod greeter;
pub mod macro_caller;
pub mod service;
pub mod isolated;

pub use crate::greeter::format_greeting;

/// Mentions string_only_fn and unused_greeting in doc comment
pub fn run() -> String {
    let _literal = "string_only_fn unused_greeting";
    let _raw = r#"string_only_fn"#;
    let _style = greeter::GreetingStyle::Formal;
    let _greeter = greeter::Greeter;
    let _prefix = greeter::DEFAULT_PREFIX;
    let _count = greeter::GLOBAL_COUNTER;
    let _tag = greeting_tag!();
    fn _check<T: greeter::Formatter>(_: &T) {}
    greeter::format_greeting("world")
}
