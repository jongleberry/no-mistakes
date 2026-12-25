use ra_ap_rustc_lexer::{strip_shebang, tokenize, FrontmatterAllowed, TokenKind};

pub fn count_code_lines(source: &str) -> usize {
    let source = source.strip_prefix('\u{FEFF}').unwrap_or(source);
    let mut offset = strip_shebang(source).unwrap_or(0);
    let mut count = 0;
    let mut line = 0usize;
    let mut last_counted: Option<usize> = None;
    for token in tokenize(&source[offset..], FrontmatterAllowed::No) {
        let end = offset + token.len as usize;
        let text = &source[offset..end];
        let non_code = matches!(
            token.kind,
            TokenKind::Whitespace | TokenKind::LineComment { .. } | TokenKind::BlockComment { .. }
        );
        if non_code {
            line += text.bytes().filter(|&byte| byte == b'\n').count();
        } else if !text.contains('\n') {
            if last_counted != Some(line) {
                count += 1;
                last_counted = Some(line);
            }
        } else {
            for (idx, segment) in text.split('\n').enumerate() {
                let current = line + idx;
                if !segment.trim().is_empty() && last_counted != Some(current) {
                    count += 1;
                    last_counted = Some(current);
                }
            }
            line += text.bytes().filter(|&byte| byte == b'\n').count();
        }
        offset = end;
    }
    count
}
