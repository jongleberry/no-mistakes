pub mod sub;

pub struct Greeter;

impl Greeter {
    pub const MAX_LEN: usize = 64;

    pub fn new() -> Self {
        Self
    }

    fn private_impl_helper(&self) {}
}

pub mod api {
    pub fn serve() -> &'static str {
        "ok"
    }
}

pub struct MacroOnlyTarget;

pub const SECOND_LIMIT: usize = 5;
pub const FORMAT_ONLY_LIMIT: usize = 16;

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
pub const SAMPLE_LIMIT: usize = 20;
pub const HEX_ESCAPE_LIMIT: usize = 30;
pub const UNICODE_ESCAPE_LIMIT: usize = 40;
pub const CONTINUATION_LIMIT: usize = 50;
pub const RAW_TEMPLATE_LIMIT: usize = 60;
pub const ESCAPED_DOUBLE_BRACE: usize = 70;
pub const cafe: usize = 80;
