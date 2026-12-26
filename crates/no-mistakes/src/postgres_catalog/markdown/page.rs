pub(super) enum Inline {
    Text(String),
    Code(String),
}

pub(super) struct Page {
    blocks: Vec<String>,
}

impl Page {
    pub(super) fn new() -> Self {
        Self { blocks: Vec::new() }
    }

    pub(super) fn heading(&mut self, level: u8, content: impl IntoIterator<Item = Inline>) {
        let mut line = "#".repeat(usize::from(level));
        line.push(' ');
        for inline in content {
            write_inline(&mut line, &inline, false, false);
        }
        self.blocks.push(line);
    }

    pub(super) fn paragraph(&mut self, content: impl IntoIterator<Item = Inline>) {
        let mut line = String::new();
        for inline in content {
            let at_block_start = line.is_empty();
            write_inline(&mut line, &inline, false, at_block_start);
        }
        self.blocks.push(line);
    }

    pub(super) fn sql(&mut self, literal: &str) {
        let fence = "`".repeat(max_backtick_run(literal).max(2) + 1);
        let mut block = format!("{fence}sql\n{literal}");
        if !literal.is_empty() && !literal.ends_with('\n') {
            block.push('\n');
        }
        block.push_str(&fence);
        self.blocks.push(block);
    }

    pub(super) fn table<const N: usize>(
        &mut self,
        headers: [&'static str; N],
        rows: impl IntoIterator<Item = [Inline; N]>,
    ) {
        let mut table = String::new();
        write_row(&mut table, headers.map(text));
        table.push('\n');
        table.push('|');
        for _ in 0..N {
            table.push_str(" --- |");
        }
        for row in rows {
            table.push('\n');
            write_row(&mut table, row);
        }
        self.blocks.push(table);
    }

    pub(super) fn finish(self) -> String {
        if self.blocks.is_empty() {
            return String::new();
        }
        let mut output = self.blocks.join("\n\n");
        output.push('\n');
        output
    }
}

fn write_row(output: &mut String, cells: impl IntoIterator<Item = Inline>) {
    output.push('|');
    for value in cells {
        output.push(' ');
        // A GFM parser can retain a table escape after parsing a code span with a backslash before a pipe.
        let value = match value {
            Inline::Code(code) if code.contains("\\|") => Inline::Text(code),
            value => value,
        };
        write_inline(output, &value, true, false);
        output.push_str(" |");
    }
}

fn write_inline(output: &mut String, inline: &Inline, in_table: bool, at_block_start: bool) {
    match inline {
        Inline::Text(value) => escape_text(output, value, in_table, at_block_start),
        Inline::Code(value) => write_code_span(output, value, in_table),
    }
}

fn escape_text(output: &mut String, value: &str, in_table: bool, at_block_start: bool) {
    let mut chars = value.chars().peekable();
    let mut at_start = at_block_start;
    let mut leading_digits = false;
    while let Some(ch) = chars.next() {
        if at_start && ch == ' ' {
            output.push_str("&#x20;");
            continue;
        }
        if at_start && ch == '\t' {
            output.push_str("&#x09;");
            continue;
        }
        let block_marker = at_start && matches!(ch, '-' | '+' | '=');
        let ordered_list = leading_digits && matches!(ch, '.' | ')');
        let html_entity = ch == '&'
            && chars
                .peek()
                .is_some_and(|next| next.is_ascii_alphabetic() || *next == '#');
        let escape = matches!(
            ch,
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '~' | '!'
        ) || (in_table && ch == '|')
            || block_marker
            || ordered_list
            || html_entity;
        if escape {
            output.push('\\');
        }
        output.push(ch);
        leading_digits = (at_start || leading_digits) && ch.is_ascii_digit();
        at_start = false;
    }
}

fn write_code_span(output: &mut String, value: &str, in_table: bool) {
    let rendered = if in_table && value.contains('|') {
        std::borrow::Cow::Owned(value.replace('|', "\\|"))
    } else {
        std::borrow::Cow::Borrowed(value)
    };
    let fence = "`".repeat(max_backtick_run(&rendered) + 1);
    let pad = rendered.starts_with('`')
        || rendered.ends_with('`')
        || (rendered.starts_with(' ')
            && rendered.ends_with(' ')
            && rendered.bytes().any(|b| b != b' '));
    output.push_str(&fence);
    if pad {
        output.push(' ');
    }
    output.push_str(&rendered);
    if pad {
        output.push(' ');
    }
    output.push_str(&fence);
}

fn max_backtick_run(value: &str) -> usize {
    let (mut best, mut run) = (0, 0);
    for byte in value.bytes() {
        if byte == b'`' {
            run += 1;
            best = best.max(run);
        } else {
            run = 0;
        }
    }
    best
}

pub(super) fn code(value: impl AsRef<str>) -> Inline {
    literal_code(one_line(value.as_ref()))
}

pub(super) fn expression(value: &str) -> Inline {
    if value.contains(['\r', '\n']) {
        return Inline::Text(format!("Escaped SQL {}", one_line(value)));
    }
    literal_code(value.into())
}

fn literal_code(value: String) -> Inline {
    if value.is_empty() {
        return Inline::Text(String::new());
    }
    Inline::Code(value)
}

pub(super) fn text(value: impl AsRef<str>) -> Inline {
    Inline::Text(one_line(value.as_ref()))
}

// Escape literal backslashes first so the line-break markers remain unambiguous.
fn one_line(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\r', "\\r")
        .replace('\n', "\\n")
}
