use super::super::super::lex::{identifier, Word};
use super::super::case_unset::{extract_single_var, CaseUnsetCtx};
use super::super::state::{ArrayState, State};
use super::{has_expansion, indexed_name, single_word};

pub(in super::super) fn quoted_array_expansion(raw: &str) -> Option<&str> {
    raw.strip_prefix("\"${")?
        .strip_suffix("[@]}\"")
        .filter(|name| identifier(name))
}

fn safe_static_indexed(item: &str) -> Option<(&str, bool)> {
    let (name, index) = item.strip_suffix(']')?.split_once('[')?;
    if !identifier(name) || index.is_empty() || index.contains(['[', ']']) {
        return None;
    }
    if matches!(index, "@" | "*") {
        Some((name, true))
    } else if index.bytes().all(|b| b.is_ascii_digit()) {
        Some((name, false))
    } else {
        None
    }
}

fn unset_static_items(
    items: &[String],
    had_end_opts: bool,
    state: &mut State,
    case_ctx: &mut dyn CaseUnsetCtx,
) -> bool {
    if !had_end_opts && items.iter().any(|item| item.starts_with('-')) {
        return false;
    }
    if !items
        .iter()
        .all(|item| identifier(item) || safe_static_indexed(item).is_some())
    {
        return false;
    }
    for item in items {
        if let Some((name, whole)) = safe_static_indexed(item) {
            if whole {
                unset_name(state, name, case_ctx);
            } else {
                unset_element(state, name, case_ctx);
            }
        } else {
            unset_name(state, item, case_ctx);
        }
    }
    true
}

pub(in super::super) fn forget_unset<'w, 'a: 'w>(
    words: impl Iterator<Item = &'w Word<'a>>,
    state: &mut State,
    case_ctx: &mut dyn CaseUnsetCtx,
) {
    let mut end_opts = false;
    let mut dynamic = false;
    for word in words {
        let parsed = single_word(word.raw);
        if !end_opts {
            if let Some(flag) = parsed.as_deref() {
                if !has_expansion(word.raw) {
                    if flag == "-v" {
                        continue;
                    }
                    if flag == "--" {
                        end_opts = true;
                        continue;
                    }
                    if flag.starts_with('-') {
                        return;
                    }
                }
            }
        }
        let had_end_opts = end_opts;
        end_opts = true;
        match parsed {
            Some(operand) => {
                if let Some(name) = indexed_name(&operand) {
                    unset_element(state, name, case_ctx);
                } else if identifier(&operand) {
                    unset_name(state, &operand, case_ctx);
                } else if word.dynamic || has_expansion(word.raw) {
                    if let Some(items) = quoted_array_expansion(word.raw)
                        .and_then(|arr| state.static_elements.get(arr).cloned())
                    {
                        if !unset_static_items(&items, had_end_opts, state, case_ctx) {
                            dynamic = true;
                        }
                    } else if let Some(resolved) = word
                        .raw
                        .starts_with('"')
                        .then(|| extract_single_var(word.raw))
                        .flatten()
                        .and_then(|var| case_ctx.resolve(var))
                    {
                        let case_insensitive = resolved.case_insensitive;
                        let single = resolved.names.len() == 1 && !case_insensitive;
                        for name in resolved.names {
                            if case_insensitive {
                                state.touch_ci_empty(&name);
                            }
                            if single {
                                unset_name(state, &name, case_ctx);
                            } else {
                                unset_element(state, &name, case_ctx);
                            }
                        }
                    } else {
                        dynamic = true;
                    }
                }
            }
            None => dynamic = true,
        }
    }
    if dynamic {
        state.record_dynamic_unset();
    }
}

fn unset_element(state: &mut State, name: &str, case_ctx: &mut dyn CaseUnsetCtx) {
    state.touch_empty(name);
    state.conditional.remove(name);
    if state
        .arrays
        .get(name)
        .is_some_and(|s| *s != ArrayState::Empty)
    {
        state.set_known(name, ArrayState::MaybeEmpty);
    }
    case_ctx.invalidate(name);
}

fn unset_name(state: &mut State, name: &str, case_ctx: &mut dyn CaseUnsetCtx) {
    if state.arrays.contains_key(name) {
        state.write(name, false);
    } else {
        state.touch_empty(name);
    }
    case_ctx.invalidate(name);
}
