use super::secret_expr::expr_close;

/// Mask closed `${{ ... }}` spans with `_` (preserving newlines) so bash parsers see valid words.
pub(crate) fn mask_github_expressions(text: &str) -> Option<String> {
    if !text.contains("${{") {
        return Some(text.to_owned());
    }
    let mut out = text.as_bytes().to_vec();
    let mut at = 0;
    while let Some(rel) = text[at..].find("${{") {
        let start = at + rel;
        let end = expr_close(&text[start + 3..])?;
        let close = start + 3 + end + 2;
        for byte in &mut out[start..close] {
            if *byte != b'\n' {
                *byte = b'_';
            }
        }
        at = close;
    }
    String::from_utf8(out).ok()
}
