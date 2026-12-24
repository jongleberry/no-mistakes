use parser::parse;

pub use parser::parse as parse_text;

pub fn report(text: &str) -> usize {
    parse(text)
}
