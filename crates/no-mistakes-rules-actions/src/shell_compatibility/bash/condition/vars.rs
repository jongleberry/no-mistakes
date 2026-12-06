use super::super::super::lex::{child_substitution_len, skip_ansi_quote_bytes, Word};
use super::super::assign::single_word;
use rustc_hash::{FxHashMap, FxHashSet};

pub(super) fn arith_body(raw: &str) -> Option<&str> {
    raw.strip_prefix("((")?.strip_suffix("))")
}

pub(super) fn is_arith_cmp(raw: &str) -> bool {
    matches!(raw, "-eq" | "-ne" | "-lt" | "-le" | "-gt" | "-ge")
}

pub(in super::super) fn scan_arith_writes(expr: &str, on_write: &mut dyn FnMut(Option<&str>)) {
    let bytes = expr.as_bytes();
    let ends = bracket_ends(bytes);
    let mut i = 0;
    while i < bytes.len() {
        if matches!(bytes[i], b'$' | b'`') {
            if let Some(len) = child_substitution_len(&expr[i..]) {
                on_write(None);
                i += len;
            } else {
                i += 1;
            }
        } else if bytes[i] == b'_' || bytes[i].is_ascii_alphabetic() {
            let start = i;
            while i < bytes.len() && (bytes[i] == b'_' || bytes[i].is_ascii_alphanumeric()) {
                i += 1;
            }
            let ident = &expr[start..i];
            let mut after = bytes.len() - bytes[i..].trim_ascii_start().len();
            if bytes.get(after) == Some(&b'[') {
                after = ends.get(&after).copied().unwrap_or(bytes.len());
                after = bytes.len() - bytes[after..].trim_ascii_start().len();
            }
            let parameter_write = bytes[..start].ends_with(b"${")
                && super::arith::is_parameter_assignment(&bytes[after..]);
            if parameter_write
                || has_inc_dec_before(bytes, start)
                || has_arith_write_after(bytes, after)
            {
                on_write(Some(ident));
            }
        } else {
            i += 1;
        }
    }
}

fn bracket_ends(bytes: &[u8]) -> FxHashMap<usize, usize> {
    let mut pending = Vec::new();
    let mut ends = FxHashMap::default();
    for (offset, byte) in bytes.iter().enumerate() {
        match byte {
            b'[' => pending.push(offset),
            b']' => {
                if let Some(start) = pending.pop() {
                    ends.insert(start, offset + 1);
                }
            }
            _ => {}
        }
    }
    ends
}

fn has_inc_dec_before(bytes: &[u8], start: usize) -> bool {
    let trimmed = bytes[..start].trim_ascii_end();
    trimmed.ends_with(b"++") || trimmed.ends_with(b"--")
}

fn has_arith_write_after(bytes: &[u8], i: usize) -> bool {
    let rest = &bytes[i..];
    rest.starts_with(b"++")
        || rest.starts_with(b"--")
        || (rest.starts_with(b"=") && !rest.starts_with(b"=="))
        || matches!(
            rest.get(..2),
            Some(b"+=" | b"-=" | b"*=" | b"/=" | b"%=" | b"&=" | b"^=" | b"|=")
        )
        || matches!(rest.get(..3), Some(b"<<=" | b">>="))
}

pub(super) fn collect_vars(words: &[&Word<'_>], vars: &mut FxHashSet<String>) {
    let in_cond = words.iter().any(|w| w.raw == "[[");
    let mut prev = "";
    let mut prev_var_test = false;
    for (idx, word) in words.iter().enumerate() {
        let raw = word.raw;
        if prev_var_test {
            collect_identifiers(raw, vars);
        }
        if let Some(expr) = arith_body(raw) {
            collect_identifiers(expr, vars);
        } else {
            collect_dollar_vars(raw, vars);
            if in_cond
                && (is_arith_cmp(prev) || words.get(idx + 1).is_some_and(|n| is_arith_cmp(n.raw)))
            {
                collect_identifiers(raw, vars);
            }
        }
        prev = raw;
        prev_var_test = matches!(raw, "-v" | "-R")
            || (!in_cond && matches!(single_word(raw).as_deref(), Some("-v" | "-R")));
    }
}

pub(in super::super) fn collect_identifiers(expr: &str, vars: &mut FxHashSet<String>) {
    collect_names(expr, vars, false);
}

pub(super) fn collect_arithmetic_reads(expr: &str, vars: &mut FxHashSet<String>) {
    collect_dollar_vars(expr, vars);
    collect_names(expr, vars, true);
}

fn collect_names(expr: &str, vars: &mut FxHashSet<String>, reads_only: bool) {
    let bytes = expr.as_bytes();
    let ends = reads_only.then(|| bracket_ends(bytes));
    let mut i = 0;
    while i < bytes.len() {
        if reads_only && bytes[i].is_ascii_digit() {
            while bytes
                .get(i)
                .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'#' | b'@' | b'_'))
            {
                i += 1;
            }
        } else if bytes[i] == b'_' || bytes[i].is_ascii_alphabetic() {
            let start = i;
            while i < bytes.len() && (bytes[i] == b'_' || bytes[i].is_ascii_alphanumeric()) {
                i += 1;
            }
            if ends
                .as_ref()
                .is_none_or(|ends| !is_assignment_target(bytes, i, ends))
            {
                vars.insert(expr[start..i].to_owned());
            }
        } else {
            i += 1;
        }
    }
}

fn is_assignment_target(bytes: &[u8], end: usize, brackets: &FxHashMap<usize, usize>) -> bool {
    let next = bytes.len() - bytes[end..].trim_ascii_start().len();
    let tail = &bytes[brackets.get(&next).copied().unwrap_or(next)..];
    let tail = tail.trim_ascii_start();
    tail.starts_with(b"=") && !tail.starts_with(b"==")
}
fn collect_dollar_vars(raw: &str, vars: &mut FxHashSet<String>) {
    let bytes = raw.as_bytes();
    let (mut i, mut double_quoted) = (0, false);
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'\'' if !double_quoted => {
                i += 1;
                while i < bytes.len() && bytes[i] != b'\'' {
                    i += 1;
                }
                i += 1;
            }
            b'"' => {
                double_quoted = !double_quoted;
                i += 1;
            }
            b'$' if !double_quoted && bytes.get(i + 1) == Some(&b'\'') => {
                i = skip_ansi_quote_bytes(bytes, i);
            }
            b'$' => {
                i += 1;
                let braced = bytes.get(i) == Some(&b'{');
                if braced {
                    i += 1 + usize::from(matches!(bytes.get(i + 1), Some(b'!' | b'#')));
                }
                if bytes
                    .get(i)
                    .is_some_and(|&b| b == b'_' || b.is_ascii_alphabetic())
                {
                    let start = i;
                    while bytes
                        .get(i)
                        .is_some_and(|&b| b == b'_' || b.is_ascii_alphanumeric())
                    {
                        i += 1;
                    }
                    vars.insert(raw[start..i].to_owned());
                    if braced {
                        if let Some(expr) = super::substring::expression(raw, i) {
                            collect_identifiers(expr, vars);
                        }
                    }
                }
            }
            _ => i += 1,
        }
    }
}
