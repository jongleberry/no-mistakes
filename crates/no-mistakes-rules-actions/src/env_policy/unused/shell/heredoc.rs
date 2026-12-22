use super::ScopeScan;
use crate::download_integrity::words;

pub(super) fn scan_heredoc_bodies(script: &str, parsed: &words::Parse, scan: &mut ScopeScan) {
    if parsed.heredoc_bodies.is_empty() {
        return;
    }
    let chars: Vec<char> = script.chars().collect();
    for body in &parsed.heredoc_bodies {
        if body.quoted {
            continue;
        }
        let text: String = chars[body.range.clone()].iter().collect();
        scan_heredoc_body(&text, scan);
    }
}

fn scan_heredoc_body(text: &str, scan: &mut ScopeScan) {
    let chars: Vec<char> = text.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '`' && !escaped(&chars, index) {
            scan.hide("uses command substitution in an unquoted heredoc, so environment readers cannot be proven absent");
        }
        if chars[index] != '$' || escaped(&chars, index) {
            index += 1;
            continue;
        }
        match chars.get(index + 1) {
            Some('(') => {
                scan.hide("uses command or arithmetic substitution in an unquoted heredoc, so environment readers cannot be proven absent");
                index += 2;
            }
            Some('{') => {
                let start = index + 2;
                let mut end = start;
                while end < chars.len() && chars[end] != '}' {
                    end += 1;
                }
                if end == chars.len() {
                    scan.hide("uses an unterminated expansion in an unquoted heredoc, so environment readers cannot be proven absent");
                    break;
                }
                let body: String = chars[start..end].iter().collect();
                super::classify_braced(&body, scan);
                if body.contains('$') || body.contains('`') {
                    scan.hide("uses nested expansion text in an unquoted heredoc, so environment readers cannot be proven absent");
                }
                index = end + 1;
            }
            Some(ch) if ch.is_ascii_alphabetic() || *ch == '_' => {
                let start = index + 1;
                let mut end = start;
                while end < chars.len() && (chars[end].is_ascii_alphanumeric() || chars[end] == '_')
                {
                    end += 1;
                }
                scan.reader(chars[start..end].iter().collect());
                index = end;
            }
            _ => index += 1,
        }
    }
}

fn escaped(chars: &[char], index: usize) -> bool {
    let mut count = 0;
    let mut at = index;
    while at > 0 && chars[at - 1] == '\\' {
        count += 1;
        at -= 1;
    }
    count % 2 == 1
}
