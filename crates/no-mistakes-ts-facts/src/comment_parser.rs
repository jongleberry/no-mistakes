include!("comment_parser/core.rs");
include!("comment_parser/comment_parser_html.rs");
include!("comment_parser/comment_parser_modes.rs");
include!("comment_parser/extract_all.rs");
include!("comment_parser/raw_html.rs");

#[cfg(test)]
mod extract_all_tests;

pub fn rule_part_matches(rule_part: &str, rule_id: &str) -> bool {
    rule_part.strip_prefix(rule_id).is_some_and(|suffix| {
        suffix.is_empty() || suffix.starts_with(':') || suffix.starts_with(char::is_whitespace)
    })
}

#[cfg(test)]
mod line_tests;
