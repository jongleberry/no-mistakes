use super::super::super::lex::{assignment, command_words, identifier, Word};
use super::super::{assign::has_expansion, case_unset::extract_single_var};
use super::dependencies::literal_word;
use super::vars::{arith_body, is_arith_cmp, scan_arith_writes};

pub(in super::super) fn collect_arithmetic_writes(
    words: &[Word<'_>],
    mut on_write: impl FnMut(Option<&str>),
) {
    let opaque = visit_arithmetic(words, &mut on_write, scan_arith_writes);
    if opaque {
        on_write(None);
    }
}

pub(in super::super) fn collect_pattern_writes(
    words: &[Word<'_>],
    mut on_write: impl FnMut(Option<&str>),
) {
    for word in words.iter().take_while(|word| word.raw != "*") {
        collect_word_writes(word, &mut on_write);
    }
}

pub(in super::super) fn collect_word_writes(
    word: &Word<'_>,
    on_write: &mut dyn FnMut(Option<&str>),
) {
    super::arith::scan_inline_arith_writes(
        word.raw,
        &word.comment_ranges,
        on_write,
        scan_arith_writes,
    );
}

pub(in super::super) fn collect_word_writes_with_offsets(
    word: &Word<'_>,
    on_write: &mut dyn FnMut(usize, Option<&str>),
) {
    super::arith::scan_inline_arith_writes_with_offsets(
        word.raw,
        &word.comment_ranges,
        on_write,
        |offset, expr, on_write| scan_arith_writes(expr, &mut |name| on_write(offset, name)),
    );
}

pub(super) fn visit_arithmetic(
    words: &[Word<'_>],
    on_write: &mut dyn FnMut(Option<&str>),
    mut scan: impl FnMut(&str, &mut dyn FnMut(Option<&str>)),
) -> bool {
    let mut opaque_operand = false;
    let mut cmd = command_words(words).skip_while(|word| assignment(word.raw).is_some());
    if let Some(first) = cmd.next() {
        if let Some(expr) = arith_body(first.raw) {
            scan(expr, on_write);
        } else if first.raw == "for" {
            if let Some(expr) = cmd.next().and_then(|w| arith_body(w.raw)) {
                scan(expr, on_write);
            }
        } else if matches!(first.raw, "[[" | "[" | "test") {
            let arguments: Vec<_> = std::iter::once(first).chain(cmd).collect();
            opaque_operand |=
                visit_variable_test_subscripts(&arguments, |expr| scan(expr, on_write));
            if first.raw == "[[" {
                for triple in arguments[1..].windows(3) {
                    let [left, operator, right] = [triple[0].raw, triple[1].raw, triple[2].raw];
                    if binary_comparison(left, operator, right) {
                        opaque_operand |= scan_operand(left, on_write, &mut scan);
                        opaque_operand |= scan_operand(right, on_write, &mut scan);
                    }
                }
            }
        } else if first.raw == "let" {
            for arg in cmd {
                opaque_operand |= scan_operand(arg.raw, on_write, &mut scan);
            }
        }
    }
    super::arith::scan_subscript_writes(words, on_write, &mut scan);
    for word in words {
        super::arith::scan_inline_arith_writes(word.raw, &word.comment_ranges, on_write, &mut scan);
    }
    opaque_operand
}

pub(super) fn binary_comparison(left: &str, op: &str, right: &str) -> bool {
    let boundary = |word| matches!(word, "[[" | "]]" | "[" | "]" | "(" | ")" | "&&" | "||");
    is_arith_cmp(op) && !boundary(left) && !boundary(right)
}

fn scan_operand(
    raw: &str,
    on_write: &mut dyn FnMut(Option<&str>),
    scan: &mut impl FnMut(&str, &mut dyn FnMut(Option<&str>)),
) -> bool {
    if numeric_expansion(raw) {
        return false;
    }
    if has_expansion(raw) && extract_single_var(raw).is_none() {
        return true;
    }
    let operand = literal_word(raw);
    scan(operand.as_deref().unwrap_or(raw), on_write);
    false
}

fn numeric_expansion(raw: &str) -> bool {
    let raw = raw
        .strip_prefix('"')
        .and_then(|body| body.strip_suffix('"'))
        .unwrap_or(raw);
    if let Some(body) = raw.strip_prefix("$((") {
        return super::arith::matching_arith_end(body).is_some_and(|end| end + 2 == body.len());
    }
    if matches!(
        raw,
        "$?" | "$#" | "$$" | "$!" | "${?}" | "${#}" | "${$}" | "${!}"
    ) {
        return true;
    }
    length_parameter(raw).is_some()
}

pub(super) fn numeric_assignment(raw: &str) -> bool {
    let raw = raw
        .strip_prefix('"')
        .and_then(|body| body.strip_suffix('"'))
        .unwrap_or(raw);
    raw.split_once('=')
        .is_some_and(|(_, rhs)| numeric_expansion(rhs))
}

pub(super) fn named_length_expansion(raw: &str) -> bool {
    length_parameter(raw.trim_matches('"'))
        .is_some_and(|parameter| identifier(parameter.split('[').next().unwrap_or(parameter)))
}

fn length_parameter(raw: &str) -> Option<&str> {
    let parameter = raw.strip_prefix("${#")?.strip_suffix('}')?;
    let valid = if let Some(open) = parameter.find('[') {
        identifier(&parameter[..open])
            && super::arith::closing_bracket(parameter.as_bytes(), open)
                .is_some_and(|end| end + 1 == parameter.len())
    } else {
        identifier(parameter)
            || matches!(parameter, "@" | "*")
            || (!parameter.is_empty() && parameter.bytes().all(|byte| byte.is_ascii_digit()))
    };
    valid.then_some(parameter)
}

pub(super) fn visit_variable_test_subscripts(
    words: &[&Word<'_>],
    mut visit: impl FnMut(&str),
) -> bool {
    let words = if words.first().is_some_and(|word| word.raw == "!") {
        &words[1..]
    } else {
        words
    };
    if !words
        .first()
        .is_some_and(|word| matches!(word.raw, "[[" | "[" | "test"))
    {
        return false;
    }
    let mut expanded_target = false;
    for pair in words.windows(2) {
        let operator = pair[0].raw;
        if operator == "-v" || matches!(literal_word(operator).as_deref(), Some("-v")) {
            let target = pair[1].raw;
            if has_expansion(target) {
                expanded_target = true;
            } else if let Some(value) = literal_word(target) {
                if let Some(subscript) = super::arith::indexed_subscript(&value) {
                    visit(subscript);
                }
            }
        }
    }
    expanded_target
}

#[cfg(test)]
mod tests;
