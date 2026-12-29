use super::{leading_comment_text, DISABLE_FILE};
use no_mistakes_ts_facts::comment_parser::is_word_char;

#[doc(hidden)]
pub fn scan_file_directives(
    source: &str,
    mut accept: impl FnMut(u32, &str) -> bool,
) -> Option<u32> {
    let mut in_block_comment = false;
    let mut saw_hash_attribute = false;
    let mut marker = DocumentMarker::FirstLine;

    for (index, line) in source.trim_start_matches('\u{FEFF}').lines().enumerate() {
        let mut rest = line.trim();
        if !in_block_comment && marker.skips(rest) {
            continue;
        }

        loop {
            if rest.is_empty() {
                break;
            }

            if in_block_comment {
                let Some(end) = rest.find("*/") else {
                    break;
                };
                in_block_comment = false;
                rest = rest[end + 2..].trim();
                continue;
            }

            if rest.starts_with("/*") {
                let Some(end) = rest.find("*/") else {
                    in_block_comment = true;
                    break;
                };
                rest = rest[end + 2..].trim();
                continue;
            }

            let comment_prefix_is_slash = rest.starts_with("//");
            saw_hash_attribute |= hash_attribute_comment_line(rest);
            if marker == DocumentMarker::AfterFrontMatter && !rest.starts_with("<!--") {
                return None;
            }
            let Some(rest) = leading_comment_text(rest) else {
                // Front matter holds YAML, so its keys do not end a Markdown header.
                if marker == (DocumentMarker::Opened { front_matter: true }) {
                    marker = DocumentMarker::InsideFrontMatter;
                    break;
                }
                return None;
            };
            let Some(after_directive) = rest.strip_prefix(DISABLE_FILE) else {
                break;
            };
            if saw_hash_attribute && comment_prefix_is_slash {
                return None;
            }
            let line = (index + 1) as u32;
            if accept(line, after_directive.trim()) {
                return Some(line);
            }
            break;
        }
    }

    None
}

/// A `---` before any content starts a YAML document or Markdown front matter.
/// Comments may follow the first one. After the closing one only an HTML comment is
/// still in the header: in YAML a second `---` starts another document.
#[derive(Clone, Copy, PartialEq)]
enum DocumentMarker {
    FirstLine,
    AfterComment,
    Opened { front_matter: bool },
    InsideFrontMatter,
    AfterFrontMatter,
    Absent,
}

impl DocumentMarker {
    /// Moves over one line and says whether the header scan can skip it.
    fn skips(&mut self, line: &str) -> bool {
        let (next, skip) = match (*self, line) {
            (state, "") => (state, true),
            // A PHP comment must follow the opening tag. Anything before it is output.
            (Self::FirstLine, tag) if tag.eq_ignore_ascii_case("<?php") => (Self::Absent, true),
            (Self::FirstLine, "---") => (Self::Opened { front_matter: true }, true),
            (Self::AfterComment, "---") => (
                Self::Opened {
                    front_matter: false,
                },
                true,
            ),
            (Self::Opened { front_matter: true } | Self::InsideFrontMatter, "---" | "...") => {
                (Self::AfterFrontMatter, true)
            }
            (Self::InsideFrontMatter, _) => (Self::InsideFrontMatter, true),
            (Self::FirstLine | Self::AfterComment, _) if line.starts_with('#') => {
                (Self::AfterComment, false)
            }
            (Self::FirstLine | Self::AfterComment, _) => (Self::Absent, false),
            (state, _) => (state, false),
        };
        *self = next;
        skip
    }
}

fn hash_attribute_comment_line(line: &str) -> bool {
    line.starts_with("#![")
        || line
            .strip_prefix("#[")
            .and_then(|rest| rest.chars().next())
            .is_some_and(is_word_char)
}

#[cfg(test)]
#[path = "header_tests.rs"]
mod tests;
