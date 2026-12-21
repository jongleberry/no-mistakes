pub trait Formatter {
    fn format_value(&self) -> &'static str;
}

pub fn format_label() -> &'static str {
    "label"
}
