use std::borrow::Cow;

pub(super) fn unsupported_escape_line(source: &str) -> Option<usize> {
    let (line, escape) = directive(source, "#", "escape")?;
    (escape != "\\").then_some(line)
}

pub(super) fn detect_frontend(source: &str) -> Option<(usize, Cow<'_, str>)> {
    let (header, skipped) = if source.starts_with("#!") {
        (source.split_once('\n')?.1, 1)
    } else {
        (source, 0)
    };
    if let Some((line, value)) =
        directive(header, "#", "syntax").or_else(|| directive(header, "//", "syntax"))
    {
        let image = value.split_once(' ').map_or(value, |(image, _)| image);
        return Some((line + skipped, Cow::Borrowed(image)));
    }
    if !header.trim_start().starts_with('{') {
        return None;
    }
    let object: serde_json::Value = serde_json::from_str(header).ok()?;
    let image = object.get("syntax")?.as_str()?;
    let first_line = header
        .lines()
        .take_while(|line| line.trim().is_empty())
        .count()
        + 1;
    Some((skipped + first_line, Cow::Owned(image.to_owned())))
}

fn directive<'a>(source: &'a str, prefix: &str, wanted: &str) -> Option<(usize, &'a str)> {
    let mut seen = 0_u8;
    for (index, line) in source.lines().enumerate() {
        let header = if wanted == "escape" {
            line.trim_start()
        } else {
            line
        };
        let (key, value) = header
            .strip_prefix(prefix)?
            .trim_start_matches(is_directive_whitespace)
            .split_once('=')?;
        let key = key.trim_end_matches(is_directive_whitespace);
        let bit = if key.eq_ignore_ascii_case("syntax") {
            1
        } else if key.eq_ignore_ascii_case("escape") {
            2
        } else if key.eq_ignore_ascii_case("check") {
            4
        } else {
            break;
        };
        if value.is_empty() || seen & bit != 0 {
            break;
        }
        if key.eq_ignore_ascii_case(wanted) {
            return Some((index + 1, value.trim_matches(is_directive_whitespace)));
        }
        seen |= bit;
    }
    None
}

fn is_directive_whitespace(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\r' | '\n' | '\x0c')
}
