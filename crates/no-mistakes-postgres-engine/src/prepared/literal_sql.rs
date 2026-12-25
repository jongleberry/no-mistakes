use crate::embedded::EmbeddedSqlSourcePosition;
use crate::sql_identifier_syntax::helper_recovery::sql_text::coordinate;
use crate::EmbeddedSqlCall;
use std::ops::Range;

pub(super) struct CallCollector<'a> {
    pub(super) source: &'a str,
    pub(super) calls: Vec<EmbeddedSqlCall>,
    stamp: u32,
}

impl<'a> CallCollector<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self {
            source,
            calls: Vec::new(),
            stamp: 0,
        }
    }

    pub(super) fn next_stamp(&mut self) -> u32 {
        self.stamp = self.stamp.wrapping_add(1);
        self.stamp
    }

    pub(super) fn into_calls(self) -> Vec<EmbeddedSqlCall> {
        self.calls
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct LiteralSql {
    pub text: String,
    pub positions: Vec<EmbeddedSqlSourcePosition>,
    line: u32,
    column: u32,
}

impl LiteralSql {
    pub(super) fn new() -> Self {
        Self {
            text: String::new(),
            positions: Vec::new(),
            line: 1,
            column: 1,
        }
    }

    pub(super) fn append(&mut self, text: &str, source_line: u32, exact_lines: bool) {
        for (index, segment) in text.split_inclusive('\n').enumerate() {
            self.positions.push(EmbeddedSqlSourcePosition {
                sql_line: self.line,
                sql_column: self.column,
                source_line: source_line + if exact_lines { index as u32 } else { 0 },
                source_path: None,
                inserted: false,
            });
            if segment.ends_with('\n') {
                self.line += 1;
                self.column = 1;
            } else {
                self.column += segment.chars().count() as u32;
            }
        }
        self.text.push_str(text);
    }

    /// Replace parts of the finished text and keep every position on the
    /// character it named. The ranges are sorted and apart, and neither side
    /// holds a newline.
    pub(super) fn replace(&mut self, edits: &[(Range<usize>, String)]) {
        // From the end, so the ranges still ahead keep their offsets.
        for (range, replacement) in edits.iter().rev() {
            let (line, column) =
                coordinate(&self.text, range.start).expect("a range inside the text");
            let old = self.text[range.clone()].chars().count() as u32;
            let new = replacement.chars().count() as u32;
            for position in &mut self.positions {
                if position.sql_line == line && position.sql_column > column {
                    position.sql_column = if position.sql_column < column + old {
                        column
                    } else {
                        position.sql_column - old + new
                    };
                }
            }
            self.text.replace_range(range.clone(), replacement);
        }
    }
}

pub(super) fn unescape_c_style(inner: &str) -> Option<String> {
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        let escaped = match chars.next()? {
            '\\' => '\\',
            '"' => '"',
            '\'' => '\'',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            '0' => '\0',
            _ => return None,
        };
        out.push(escaped);
    }
    Some(out)
}
