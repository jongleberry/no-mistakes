//! Stdout formatting helpers for `echo` and `printf` commands fed to a shell.

use super::super::{Text, Word};

enum Spec {
    Raw,
    Breaks,
    Quoted,
}

pub(super) fn echo_stdout(args: &[Word]) -> Option<Text> {
    let skip = args
        .iter()
        .take_while(|word| {
            word.text().strip_prefix('-').is_some_and(|flags| {
                !flags.is_empty() && flags.bytes().all(|b| matches!(b, b'n' | b'e' | b'E'))
            })
        })
        .count();
    let rest = &args[skip..];
    (!rest.is_empty()).then(|| line_breaks(&Text::join(rest.iter().map(|word| &word.value))))
}

pub(super) fn printf_stdout(args: &[Word]) -> Option<Text> {
    let args = match args.first() {
        Some(word) if word.text() == "--" => &args[1..],
        Some(word) if word.text().starts_with("-v") => return None,
        _ => args,
    };
    let first = args.first()?;
    let rest = &args[1..];
    if rest.is_empty() {
        return Some(line_breaks(&first.value));
    }
    format_printf(&first.value, rest)
}

/// `printf` turns a written `\n` into a line break.
fn line_breaks(source: &Text) -> Text {
    let mut out = Text::default();
    let mut start = 0;
    for (at, _) in source.text.match_indices("\\n") {
        out.push_from(source, start..at);
        out.push('\n', source.offset(at));
        start = at + 2;
    }
    out.push_from(source, start..source.text.len());
    out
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
                b'\\' if bytes.get(at + 1) == Some(&b'n') => {
                    out.push('\n', format.offset(at));
                    at += 2;
                }
                b'%' if bytes.get(at + 1) == Some(&b'%') => {
                    out.push('%', format.offset(at));
                    at += 2;
                }
                b'%' => {
                    let spec = printf_spec(bytes.get(at + 1).copied())?;
                    if let Some(arg) = args.get(index) {
                        match spec {
                            Spec::Raw => out.push_from(&arg.value, 0..arg.value.text.len()),
                            Spec::Breaks => {
                                let expanded = line_breaks(&arg.value);
                                out.push_from(&expanded, 0..expanded.text.len());
                            }
                            Spec::Quoted => push_shell_quoted(&mut out, &arg.value),
                        }
                    }
                    index += 1;
                    at += 2;
                }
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

fn printf_spec(byte: Option<u8>) -> Option<Spec> {
    match byte? {
        b's' => Some(Spec::Raw),
        b'b' => Some(Spec::Breaks),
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
