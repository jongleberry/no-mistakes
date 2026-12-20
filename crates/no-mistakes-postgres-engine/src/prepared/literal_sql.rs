use crate::embedded::EmbeddedSqlSourcePosition;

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
