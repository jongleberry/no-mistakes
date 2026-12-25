use super::output::Write;
use super::shell_bash::{leading_command, Argument};

pub(super) fn brace_open(line: &str) -> bool {
    let line = line.trim();
    line == "{" || line.starts_with("{ ") || line.starts_with("{>>") || line.starts_with("{ >>")
}

pub(super) fn brace_close(line: &str) -> bool {
    line.trim().starts_with('}')
}

pub(super) fn command_assign(line: &str) -> Option<Write> {
    let line = line.trim();
    if !line.starts_with("echo") && !line.starts_with("printf") {
        return None;
    }
    let (command, arguments) = leading_command(line)?;
    let mut arguments = arguments.into_iter();
    let first = arguments.next()?;
    match command {
        "echo" => {
            let (name, value) = payload_assign(first.text)?;
            Some(Write {
                name,
                value,
                expand: !first.literal,
            })
        }
        "printf" => printf_assign(&first, arguments.next()),
        _ => None,
    }
}

fn printf_assign(format: &Argument<'_>, argument: Option<Argument<'_>>) -> Option<Write> {
    let fmt = format.text.replace("\\n", "");
    let (name, pattern) = fmt.split_once('=')?;
    if !is_output_name(name) {
        return None;
    }
    // The shell expands `${name%% *}` before `printf` sees the format.
    let expanded = !format.literal && super::expand::shortened(pattern).is_some();
    if pattern.contains('%') && !expanded {
        return argument.map(|argument| Write {
            name: name.to_string(),
            value: argument.text.to_string(),
            expand: !argument.literal,
        });
    }
    Some(Write {
        name: name.to_string(),
        value: pattern.to_string(),
        expand: !format.literal,
    })
}

fn payload_assign(payload: &str) -> Option<(String, String)> {
    let (name, value) = payload.split_once('=')?;
    is_output_name(name).then(|| (name.to_string(), value.trim().to_string()))
}

pub(super) fn inline_assign(line: &str) -> Option<(String, String)> {
    let line = line.trim();
    if line.starts_with("echo") || line.starts_with("printf") {
        return command_assign(line).map(|write| (write.name, write.value));
    }
    payload_assign(line)
}

pub(super) fn shell_assignment(line: &str) -> Option<(String, String)> {
    let line = line.trim();
    if line.starts_with("echo")
        || line.starts_with("printf")
        || line.starts_with('{')
        || line.starts_with('}')
    {
        return None;
    }
    let (name, rhs) = line.split_once('=')?;
    let name = name.trim();
    is_ident(name).then(|| (name.to_string(), rhs.trim().to_string()))
}

pub(super) fn strip_subst(value: &str) -> Option<&str> {
    let value = value.trim().trim_end_matches(';').trim();
    value
        .strip_prefix("$(")
        .and_then(|body| body.strip_suffix(')'))
        .or_else(|| {
            value
                .strip_prefix('`')
                .and_then(|body| body.strip_suffix('`'))
        })
}

pub(super) fn var_ref(value: &str) -> Option<&str> {
    if let Some(inner) = value
        .strip_prefix("${")
        .and_then(|body| body.strip_suffix('}'))
    {
        return is_ident(inner).then_some(inner);
    }
    let name = value.strip_prefix('$')?;
    is_ident(name).then_some(name)
}

pub(super) fn unquote(value: &str) -> &str {
    let value = value.trim();
    for quote in ['"', '\''] {
        if value.len() >= 2 && value.starts_with(quote) && value.ends_with(quote) {
            return &value[quote.len_utf8()..value.len() - quote.len_utf8()];
        }
    }
    value
}

pub(super) fn is_ident(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {
            chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        }
        _ => false,
    }
}

fn is_output_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {
            chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        }
        _ => false,
    }
}
