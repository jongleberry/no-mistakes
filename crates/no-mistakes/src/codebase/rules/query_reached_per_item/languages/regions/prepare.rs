use crate::codebase::lang_frontends::{mask_strings, strip_comments_keep_strings};

mod extra;

pub(super) fn prepare(source: &str, extension: &str) -> String {
    let normalized = match extension {
        "go" => neutralize_go_raw_strings(source),
        "cs" => extra::neutralize_csharp_verbatim(source),
        _ => source.to_string(),
    };
    mask_strings(&strip_comments_keep_strings(&normalized))
}

/// Go raw strings are backticks. The shared strip does not treat them as strings.
fn neutralize_go_raw_strings(source: &str) -> String {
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
        if ch == '`' {
            out.push(' ');
            index += 1;
            while index < chars.len() {
                let inner = chars[index];
                index += 1;
                if inner == '`' {
                    out.push(' ');
                    break;
                }
                out.push(if inner == '\n' { '\n' } else { ' ' });
            }
            continue;
        }
        out.push(ch);
        index += 1;
    }
    out
}

fn copy_line(chars: &[char], out: &mut String, mut index: usize) -> usize {
    while index < chars.len() && chars[index] != '\n' {
        out.push(chars[index]);
        index += 1;
    }
    index
}

fn copy_block_comment(chars: &[char], out: &mut String, mut index: usize) -> usize {
    out.push('/');
    out.push('*');
    index += 2;
    while index < chars.len() {
        out.push(chars[index]);
        if chars[index] == '*' && chars.get(index + 1) == Some(&'/') {
            out.push('/');
            return index + 2;
        }
        index += 1;
    }
    index
}

fn copy_escaped(chars: &[char], out: &mut String, start: usize, quote: char) -> usize {
    out.push(quote);
    let mut index = start + 1;
    while index < chars.len() {
        let ch = chars[index];
        out.push(ch);
        index += 1;
        if ch == '\\' && index < chars.len() {
            out.push(chars[index]);
            index += 1;
            continue;
        }
        if ch == quote {
            return index;
        }
    }
    index
}
