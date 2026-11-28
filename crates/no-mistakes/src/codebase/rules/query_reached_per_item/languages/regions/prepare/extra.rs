use super::{copy_block_comment, copy_escaped, copy_line};

/// C# verbatim strings (`@"..."`, `@$"..."`) do not use backslash escapes; `""` escapes `"`.
pub(super) fn neutralize_csharp_verbatim(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch == '/' && chars.get(index + 1) == Some(&'/') {
            index = copy_line(&chars, &mut out, index);
            continue;
        }
        if ch == '/' && chars.get(index + 1) == Some(&'*') {
            index = copy_block_comment(&chars, &mut out, index);
            continue;
        }
        if ch == '"' || ch == '\'' {
            index = copy_escaped(&chars, &mut out, index, ch);
            continue;
        }
        if ch == '@' && chars.get(index + 1) == Some(&'"') {
            out.push_str("  ");
            index = mask_verbatim(&chars, &mut out, index + 2);
            continue;
        }
        if ch == '@' && chars.get(index + 1) == Some(&'$') && chars.get(index + 2) == Some(&'"') {
            out.push_str("   ");
            index = mask_verbatim(&chars, &mut out, index + 3);
            continue;
        }
        out.push(ch);
        index += 1;
    }
    out
}

fn mask_verbatim(chars: &[char], out: &mut String, mut index: usize) -> usize {
    while index < chars.len() {
        let inner = chars[index];
        if inner == '"' {
            if chars.get(index + 1) == Some(&'"') {
                out.push_str("  ");
                index += 2;
                continue;
            }
            out.push(' ');
            return index + 1;
        }
        out.push(if inner == '\n' { '\n' } else { ' ' });
        index += 1;
    }
    index
}
