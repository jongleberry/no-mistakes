use tree_sitter::{Language, Node, Parser};

/// Keeps only the comment nodes the host grammar finds and masks every other
/// byte, so a heredoc, string or `#` inside code cannot create a directive while
/// a `#` comment that directly follows code (`x = 1# note` in Ruby) still can.
/// Returns `None` when the file does not parse cleanly; callers then keep the
/// lexical scan, which can only find more directives.
pub(super) fn host_comments(source: &str, language: &Language) -> Option<String> {
    let mut parser = Parser::new();
    parser.set_language(language).ok()?;
    let tree = parser.parse(source, None)?;
    if tree.root_node().has_error() {
        return None;
    }
    let bytes = source.as_bytes();
    let mut output = bytes.to_vec();
    let start = if bytes.starts_with(b"\xef\xbb\xbf") { 3 } else { 0 };
    for byte in &mut output[start..] {
        if !matches!(*byte, b'\n' | b'\r' | b' ' | b'\t') {
            *byte = b'x';
        }
    }
    copy_comments(tree.root_node(), bytes, &mut output);
    String::from_utf8(output).ok()
}

fn copy_comments(node: Node<'_>, bytes: &[u8], output: &mut [u8]) {
    if node.kind() == "comment" {
        let range = node.byte_range();
        output[range.clone()].copy_from_slice(&bytes[range.clone()]);
        // The line scanner needs whitespace before a `#` comment, which code
        // written directly before the comment lacks.
        if range.start > 0 && output[range.start - 1] == b'x' {
            output[range.start - 1] = b' ';
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        copy_comments(child, bytes, output);
    }
}
