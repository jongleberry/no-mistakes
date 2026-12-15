use super::lexers::{
    advance_utf8_char, find_eol, scan_block_comment, scan_dollar_quote_or_char, scan_sql_quoted,
};
use super::CommentIndex;

pub(super) fn for_sql(source: &str) -> CommentIndex {
    let mut index = CommentIndex::empty(source);
    let bytes = source.as_bytes();
    let (mut i, mut line, mut col) = (0usize, 1usize, 1usize);
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => {
                line += 1;
                col = 1;
                i += 1;
            }
            b' ' | b'\t' | b'\r' => {
                col += 1;
                i += 1;
            }
            b'-' if bytes.get(i + 1) == Some(&b'-') => {
                let (sl, sc) = (line, col);
                let start = i + 2;
                let (end, chars) = find_eol(bytes, start);
                col += 2 + chars;
                index.push_comment((sl, sc), (line, col), &source[start..end], true, None);
                i = end;
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                let (sl, sc) = (line, col);
                let start = i + 2;
                let (body_end, next_i, nl, nc) = scan_block_comment(bytes, i, line, col);
                index.push_comment((sl, sc), (nl, nc), &source[start..body_end], false, None);
                (i, line, col) = (next_i, nl, nc);
            }
            b'\'' | b'"' => {
                index.mark_code(line, col);
                (i, line, col) = scan_sql_quoted(bytes, i, line, col);
                index.mark_code(line, col.saturating_sub(1).max(1));
            }
            b'$' => {
                index.mark_code(line, col);
                (i, line, col) = scan_dollar_quote_or_char(bytes, i, line, col);
                index.mark_code(line, col.saturating_sub(1).max(1));
            }
            b';' => {
                index.mark_code(line, col);
                index.semicolons.push((line, col));
                col += 1;
                i += 1;
            }
            _ => {
                index.mark_code(line, col);
                (i, col) = advance_utf8_char(source, i, col);
            }
        }
    }
    index
}
