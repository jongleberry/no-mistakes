/// Strip comments while keeping string literals so route/queue names survive.
pub(crate) fn strip_comments_keep_strings(source: &str) -> String {
    strip_comments(source, false, false)
}
pub(crate) fn strip_comments_keep_strings_rust(source: &str) -> String {
    strip_comments(source, true, false)
}
pub(crate) fn strip_comments_keep_strings_go(source: &str) -> String {
    strip_comments(source, false, true)
}

fn strip_comments(source: &str, rust_apostrophe: bool, go_backticks: bool) -> String {
    let mut out = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    while let Some(ch) = chars.next() {
        if !rust_apostrophe && ch == '#' && chars.peek() != Some(&'[') {
            skip_line(&mut chars);
            out.push('\n');
            continue;
        }
        if ch == '/' && chars.peek() == Some(&'/') {
            chars.next();
            skip_line(&mut chars);
            out.push('\n');
            continue;
        }
        if ch == '/' && chars.peek() == Some(&'*') {
            chars.next();
            skip_block(&mut chars, &mut out, rust_apostrophe);
            continue;
        }
        if go_backticks && ch == '`' {
            out.push(ch);
            for inner in chars.by_ref() {
                out.push(inner);
                if inner == '`' {
                    break;
                }
            }
            continue;
        }
        let apostrophe = ch == '\'' && (!rust_apostrophe || single_quote_closes_on_line(&chars));
        if ch == '"' || apostrophe {
            out.push(ch);
            copy_quoted(&mut chars, &mut out, ch);
            continue;
        }
        out.push(ch);
    }
    out
}

// A lifetime or other unclosed apostrophe is not a string.
fn single_quote_closes_on_line(chars: &std::iter::Peekable<std::str::Chars<'_>>) -> bool {
    let mut escaped = false;
    for ch in chars.clone() {
        if ch == '\n' {
            return false;
        }
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '\'' {
            return true;
        }
    }
    false
}

fn skip_line(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    for ch in chars.by_ref() {
        if ch == '\n' {
            break;
        }
    }
}

fn skip_block(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    out: &mut String,
    nested: bool,
) {
    let mut depth = 1;
    while let Some(ch) = chars.next() {
        match (ch, chars.peek()) {
            ('/', Some('*')) if nested => {
                depth += 1;
                chars.next();
            }
            ('*', Some('/')) => {
                depth -= 1;
                chars.next();
                if depth == 0 {
                    break;
                }
            }
            ('\n', _) => out.push('\n'),
            _ => {}
        }
    }
}

fn copy_quoted(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    out: &mut String,
    quote: char,
) {
    let mut escaped = false;
    for ch in chars.by_ref() {
        out.push(ch);
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == quote {
            break;
        }
    }
}

#[path = "strip_strings.rs"]
mod strings;

pub(super) use strings::mask_strings_with_backticks;
pub(crate) use strings::{mask_strings, mask_triple_quoted_strings};
