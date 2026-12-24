//! Backslash removal for the three ways a shell quotes text. `emit` receives
//! each resulting character with the byte of `raw` it was written at, so a
//! reader can point back into the source.

type Emit<'a> = &'a mut dyn FnMut(usize, char);

pub(crate) fn unquoted(raw: &str, emit: Emit<'_>) {
    let mut chars = raw.char_indices();
    while let Some((at, ch)) = chars.next() {
        if ch == '\\' {
            if let Some((at, next)) = chars.next() {
                emit(at, next);
            }
        } else {
            emit(at, ch);
        }
    }
}

pub(crate) fn double_quoted(raw: &str, emit: Emit<'_>) {
    let mut chars = raw.char_indices();
    while let Some((at, ch)) = chars.next() {
        if ch != '\\' {
            emit(at, ch);
            continue;
        }
        let Some((next_at, next)) = chars.next() else {
            break;
        };
        if next == '\n' {
            continue;
        }
        if !matches!(next, '$' | '`' | '"' | '\\') {
            emit(at, '\\');
        }
        emit(next_at, next);
    }
}

pub(crate) fn ansi_c(raw: &str, emit: Emit<'_>) {
    let body = raw
        .strip_prefix("$'")
        .and_then(|rest| rest.strip_suffix('\''));
    let start = if body.is_some() { 2 } else { 0 };
    let mut chars = body.unwrap_or(raw).char_indices();
    while let Some((at, ch)) = chars.next() {
        if ch != '\\' {
            emit(start + at, ch);
            continue;
        }
        let Some((next_at, next)) = chars.next() else {
            break;
        };
        if !matches!(next, '\\' | '\'' | '"') {
            emit(start + at, '\\');
        }
        emit(start + next_at, next);
    }
}

pub(crate) fn push_unquoted(raw: &str, out: &mut String) {
    unquoted(raw, &mut |_, ch| out.push(ch));
}

pub(crate) fn push_double_quoted(raw: &str, out: &mut String) {
    double_quoted(raw, &mut |_, ch| out.push(ch));
}

pub(crate) fn push_ansi_c(raw: &str, out: &mut String) {
    ansi_c(raw, &mut |_, ch| out.push(ch));
}
