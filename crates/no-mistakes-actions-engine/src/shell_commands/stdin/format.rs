//! Stdout formatting helpers for `echo` and `printf` commands fed to a shell.

use super::super::{Text, Word};

pub(in crate::shell_commands) enum Stdout {
    Parsed(Text),
    Unread(Text),
}

enum Spec {
    Raw,
    Quoted,
}

pub(in crate::shell_commands) fn echo_stdout(args: &[Word]) -> Option<Stdout> {
    let mut interpret_escapes = false;
    let mut trailing_newline = true;
    let skip = args
        .iter()
        .take_while(|word| {
            let Some(flags) = word.text().strip_prefix('-') else {
                return false;
            };
            if flags.is_empty() || !flags.bytes().all(|b| matches!(b, b'n' | b'e' | b'E')) {
                return false;
            }
            for byte in flags.bytes() {
                match byte {
                    b'n' => trailing_newline = false,
                    b'e' => interpret_escapes = true,
                    b'E' => interpret_escapes = false,
                    _ => {}
                }
            }
            true
        })
        .count();
    let rest = &args[skip..];
    if rest.is_empty() {
        if !trailing_newline {
            return None;
        }
        let mut out = Text::default();
        let off = args.last().map_or(0, |word| word.offset);
        out.push('\n', off);
        return Some(Stdout::Parsed(out));
    }
    let mut joined = Text::join(rest.iter().map(|word| &word.value));
    if !interpret_escapes {
        if trailing_newline {
            let off = joined.at.last().copied().unwrap_or(0);
            joined.push('\n', off);
        }
        return Some(Stdout::Parsed(joined));
    }
    Some(match expand_escapes(&joined) {
        Some(mut text) => {
            if trailing_newline {
                let off = text.at.last().copied().unwrap_or(0);
                text.push('\n', off);
            }
            Stdout::Parsed(text)
        }
        None => Stdout::Unread(joined),
    })
}

pub(in crate::shell_commands) fn printf_stdout(args: &[Word]) -> Option<Stdout> {
    let args = match args.first() {
        Some(word) if word.text() == "--" => &args[1..],
        Some(word) if word.text().starts_with("-v") => return None,
        _ => args,
    };
    let first = args.first()?;
    let rest = &args[1..];
    let formatted = (first.literal || rest.is_empty())
        .then(|| format_printf(&first.value, rest))
        .flatten();
    Some(match formatted {
        Some(text) => Stdout::Parsed(text),
        None => Stdout::Unread(Text::join(args.iter().map(|word| &word.value))),
    })
}

fn simple_escape(bytes: &[u8], at: usize) -> Option<(char, usize)> {
    match bytes.get(at + 1).copied()? {
        b'n' => Some(('\n', at + 2)),
        b'\\' => Some(('\\', at + 2)),
        _ => None,
    }
}

fn expand_escapes(source: &Text) -> Option<Text> {
    let mut out = Text::default();
    let bytes = source.text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'\\' {
            let (ch, next) = simple_escape(bytes, at)?;
            out.push(ch, source.offset(at));
            at = next;
        } else {
            let ch = source.text[at..].chars().next().expect("char boundary");
            out.push(ch, source.offset(at));
            at += ch.len_utf8();
        }
    }
    Some(out)
}

fn format_printf(format: &Text, args: &[Word]) -> Option<Text> {
    let mut out = Text::default();
    let mut index = 0;
    loop {
        let start = index;
        let bytes = format.text.as_bytes();
        let mut at = 0;
        while at < bytes.len() {
            match bytes[at] {
                b'\\' => {
                    let (ch, next) = simple_escape(bytes, at)?;
                    out.push(ch, format.offset(at));
                    at = next;
                }
                b'%' => match bytes.get(at + 1).copied()? {
                    b'%' => {
                        out.push('%', format.offset(at));
                        at += 2;
                    }
                    spec => {
                        let kind = printf_spec(spec)?;
                        if let Some(arg) = args.get(index) {
                            match kind {
                                Spec::Raw => out.push_from(&arg.value, 0..arg.value.text.len()),
                                Spec::Quoted => push_shell_quoted(&mut out, &arg.value),
                            }
                        }
                        index += 1;
                        at += 2;
                    }
                },
                _ => {
                    let ch = format.text[at..].chars().next().expect("char boundary");
                    out.push(ch, format.offset(at));
                    at += ch.len_utf8();
                }
            }
        }
        if index == start || index >= args.len() {
            break;
        }
    }
    Some(out)
}

fn printf_spec(byte: u8) -> Option<Spec> {
    match byte {
        b's' => Some(Spec::Raw),
        b'q' => Some(Spec::Quoted),
        _ => None,
    }
}

fn push_shell_quoted(out: &mut Text, text: &Text) {
    if text.text.is_empty() {
        let at = text.offset(0);
        out.push('\'', at);
        out.push('\'', at);
        return;
    }
    if text
        .text
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"_-./:@+,=".contains(&b))
    {
        out.push_text(text);
        return;
    }
    out.push('\'', text.offset(0));
    let mut start = 0;
    for (at, _) in text.text.match_indices('\'') {
        out.push_from(text, start..at);
        let off = text.offset(at);
        out.push('\'', off);
        out.push('\\', off);
        out.push('\'', off);
        out.push('\'', off);
        start = at + 1;
    }
    out.push_from(text, start..text.text.len());
    out.push('\'', text.offset(text.text.len()));
}
