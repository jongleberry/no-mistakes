use super::SafeText;
use std::fmt::{self, Write};

pub(super) struct MarkdownText<'a>(pub(super) &'a str);
pub(super) struct MarkdownCode<'a>(pub(super) &'a str);

impl fmt::Display for MarkdownText<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for character in SafeText(self.0).to_string().chars() {
            if character == '&' {
                formatter.write_str("&amp;")?;
            } else {
                if matches!(
                    character,
                    '\\' | '['
                        | ']'
                        | '('
                        | ')'
                        | '<'
                        | '>'
                        | '*'
                        | '_'
                        | '~'
                        | '`'
                        | '!'
                        | '#'
                        | '|'
                        | ':'
                        | '.'
                ) {
                    formatter.write_char('\\')?;
                }
                formatter.write_char(character)?;
            }
        }
        Ok(())
    }
}

impl fmt::Display for MarkdownCode<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = SafeText(self.0).to_string();
        let max_ticks = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
        let fence = "`".repeat(max_ticks + 1);
        let pad = text.starts_with('`')
            || text.ends_with('`')
            || (text.starts_with(' ') && text.ends_with(' ') && !text.trim().is_empty());
        let padding = if pad { " " } else { "" };
        write!(formatter, "{fence}{padding}{text}{padding}{fence}")
    }
}
