pub(super) fn lint_whitespace(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{0085}')
}

pub(super) fn directive_whitespace(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

pub(super) fn oxlint_rules(text: &str) -> Vec<String> {
    let rules = text.split_once("--").map_or(text, |(rules, _)| rules);
    let end = rules
        .match_indices('-')
        .find(|(offset, _)| {
            rules[..*offset].ends_with(char::is_whitespace)
                && rules[*offset + 1..].starts_with(char::is_whitespace)
        })
        .map_or(rules.len(), |(offset, _)| offset);
    rules[..end]
        .split(|c: char| c == ',' || directive_whitespace(c))
        .filter(|rule| !rule.is_empty())
        .map(str::to_owned)
        .collect()
}

pub(super) fn header(text: &str, directive: &str) -> bool {
    text.strip_prefix(directive)
        .is_some_and(|tail| tail.is_empty() || tail.starts_with(directive_whitespace))
}

pub(super) fn typescript_text(raw: &str, block: bool) -> &str {
    if block {
        // TypeScript scans the last line of a block, including JSDoc prefixes.
        let line = raw
            .rsplit(['\n', '\r', '\u{2028}', '\u{2029}'])
            .next()
            .unwrap_or(raw);
        // On the opening line, the compiler consumed /* before whitespace;
        // stars after that whitespace cannot restart the directive prefix.
        let line = if line.len() == raw.len() {
            line
        } else {
            line.trim_start()
        };
        line.trim_start_matches(['*', '/']).trim_start()
    } else {
        raw.strip_prefix('/').unwrap_or(raw).trim_start()
    }
}

pub(super) fn rule_id(value: &str) -> &str {
    let value = value.trim_matches(directive_whitespace);
    if value.len() >= 2
        && ((value.starts_with('"') && value.ends_with('"'))
            || (value.starts_with('\'') && value.ends_with('\'')))
    {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

pub(super) fn without_reason(text: &str) -> &str {
    // ESLint's justification separator is whitespace, 2+ hyphens, whitespace.
    // Hyphens within an actual rule identifier must remain part of its name.
    for (at, c) in text.char_indices() {
        if !lint_whitespace(c) {
            continue;
        }
        let tail = &text[at + c.len_utf8()..];
        let hyphens = tail.bytes().take_while(|v| *v == b'-').count();
        if hyphens >= 2 && tail[hyphens..].starts_with(lint_whitespace) {
            return &text[..at];
        }
    }
    text
}
