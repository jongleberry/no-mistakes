use super::super::super::lex::{skip_ansi_quote_bytes, Word};
use super::super::assign::{has_expansion, single_word};
use rustc_hash::{FxHashMap, FxHashSet};

const EXTERNAL_TEST_OPS: &[&str] = &[
    "-b", "-c", "-d", "-e", "-f", "-g", "-h", "-k", "-o", "-p", "-r", "-s", "-t", "-u", "-w", "-x",
    "-G", "-L", "-N", "-O", "-S", "-ef", "-nt", "-ot",
];

pub(super) fn is_uncorrelatable_predicate(
    words: &[&Word<'_>],
    seen_functions: &FxHashMap<&str, usize>,
) -> bool {
    has_external_test_predicate(words)
        || words.iter().any(|w| has_untracked_dollar(w.raw))
        || !is_modeled_condition(words, seen_functions)
}

fn is_modeled_condition(words: &[&Word<'_>], seen_functions: &FxHashMap<&str, usize>) -> bool {
    let body = if words.first().is_some_and(|word| word.raw == "!") {
        &words[1..]
    } else {
        words
    };
    body.first().is_some_and(|head| {
        head.raw == "[["
            || head.raw.starts_with("((")
            || (matches!(head.raw, "[" | "test") && !seen_functions.contains_key(head.raw))
    })
}

pub(super) fn has_volatile_var(vars: &FxHashSet<String>) -> bool {
    vars.iter().any(|v| {
        matches!(
            v.as_str(),
            "RANDOM"
                | "SECONDS"
                | "LINENO"
                | "SRANDOM"
                | "EPOCHSECONDS"
                | "EPOCHREALTIME"
                | "BASHPID"
                | "PWD"
                | "OLDPWD"
                | "BASH_REMATCH"
                | "PIPESTATUS"
                | "BASH_COMMAND"
        )
    })
}

fn has_external_test_predicate(words: &[&Word<'_>]) -> bool {
    let body = if words.first().is_some_and(|w| w.raw == "!") {
        &words[1..]
    } else {
        words
    };
    body.split_first().is_some_and(|(head, rest)| {
        let is_test = matches!(head.raw, "[" | "test");
        let operands = if head.raw == "[" && rest.last().is_some_and(|w| w.raw == "]") {
            &rest[..rest.len() - 1]
        } else {
            rest
        };
        (is_test && has_dynamic_test_operator(operands))
            || operands.windows(2).any(|pair| {
                let op = single_word(pair[0].raw);
                matches!(op.as_deref(), Some("-v" | "-R")) && has_expansion(pair[1].raw)
            })
            || (head.raw == "[[" || is_test)
                && operands.iter().any(|w| {
                    let unquoted = (is_test && !w.dynamic && !has_expansion(w.raw))
                        .then(|| single_word(w.raw))
                        .flatten();
                    let op = unquoted.as_deref().unwrap_or(w.raw);
                    EXTERNAL_TEST_OPS.contains(&op)
                        || op == "-a"
                        || (is_test && has_unquoted_glob(w.raw))
                })
    })
}

fn has_dynamic_test_operator(operands: &[&Word<'_>]) -> bool {
    let operands = if operands.first().is_some_and(|word| word.raw == "!") {
        &operands[1..]
    } else {
        operands
    };
    if let [_, operator, _] = operands {
        if operator.dynamic || has_expansion(operator.raw) {
            return true;
        }
    }
    let operands = match operands {
        [open, inner @ .., close]
            if matches!(open.raw, "(" | "\\(") && matches!(close.raw, ")" | "\\)") =>
        {
            inner
        }
        _ => operands,
    };
    let operator = match operands {
        [op, _] | [_, op, _] => op,
        _ => return false,
    };
    operator.dynamic || has_expansion(operator.raw)
}

fn has_unquoted_glob(raw: &str) -> bool {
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
            b'*' | b'?' | b'[' if !double_quoted => return true,
            _ => i += 1,
        }
    }
    false
}

fn has_untracked_dollar(raw: &str) -> bool {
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
                    i += 1;
                }
                if is_special_param(bytes, i, braced) {
                    return true;
                }
            }
            _ => i += 1,
        }
    }
    false
}

fn is_special_param(bytes: &[u8], i: usize, braced: bool) -> bool {
    match bytes.get(i) {
        Some(b'?' | b'@' | b'*' | b'$' | b'-' | b'0'..=b'9') => true,
        Some(b'#') => {
            !braced
                || !bytes
                    .get(i + 1)
                    .is_some_and(|&b| b == b'_' || b.is_ascii_alphabetic())
        }
        // ${!name} reads whichever variable `name` holds. That target is not tracked.
        Some(b'!') => {
            !braced
                || bytes
                    .get(i + 1)
                    .is_some_and(|&b| b == b'_' || b.is_ascii_alphabetic())
        }
        _ => false,
    }
}
