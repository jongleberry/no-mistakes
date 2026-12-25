use std::ops::Range;

/// Block ranges that the Markdown parser found. Indentation alone does not make
/// a line code: a nested list item can start at any column.
#[derive(Default)]
pub(crate) struct HiddenBlocks {
    pub(crate) code: Vec<Range<usize>>,
    pub(crate) html: Vec<Range<usize>>,
}

/// Blank code blocks, and the lines of an HTML block that are indented like
/// code. Offsets and line breaks stay where they are.
pub(super) fn mask(source: &str, hidden: &HiddenBlocks) -> String {
    let mut bytes = source.as_bytes().to_vec();
    for range in &hidden.code {
        blank(&mut bytes, range.clone());
    }
    for range in &hidden.html {
        let mut start = source[..range.start].rfind('\n').map_or(0, |at| at + 1);
        for line in source[start..range.end].split_inclusive('\n') {
            if columns(line) > 3 {
                blank(&mut bytes, start..start + line.len());
            }
            start += line.len();
        }
    }
    String::from_utf8(bytes).expect("blanking whole characters preserves utf-8")
}

fn blank(bytes: &mut [u8], range: Range<usize>) {
    for byte in &mut bytes[range] {
        if *byte != b'\n' {
            *byte = b' ';
        }
    }
}

pub(super) fn columns(line: &str) -> usize {
    let mut columns = 0usize;
    for ch in line.chars() {
        match ch {
            ' ' => columns += 1,
            '\t' => columns += 4 - (columns % 4),
            _ => break,
        }
    }
    columns
}
