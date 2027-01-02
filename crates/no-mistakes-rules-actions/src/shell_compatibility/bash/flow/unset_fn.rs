use super::{
    super::{
        super::lex::Word,
        assign::{has_expansion, quoted_array_expansion, single_word},
        frames::Frame,
    },
    Flow,
};

mod array;

fn is_fn_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && !name.contains(['/', '$', '`', '=', '[', ']'])
        && !name.chars().any(char::is_whitespace)
}

fn static_word(word: &Word<'_>) -> Option<String> {
    (!word.dynamic && !has_expansion(word.raw))
        .then(|| single_word(word.raw))
        .flatten()
}

impl<'a> Flow<'a> {
    pub(super) fn forget_function_unset(&mut self, words: &[&Word<'_>], conditional: bool) {
        let mut iter = words
            .iter()
            .copied()
            .filter(|word| !word.redirect)
            .peekable();
        while iter.next_if(|word| word.raw == "builtin").is_some() {
            iter.next_if(|word| word.raw == "--");
        }
        if iter.next().is_none_or(|word| word.raw != "unset") {
            return;
        }
        let Some(second) = iter.next() else {
            return;
        };
        let Some(second_val) = static_word(second) else {
            if quoted_array_expansion(second.raw).is_some() {
                let (mut consumed, mut end_opts) = (Vec::new(), false);
                self.clear_unset_word(second, conditional, &mut end_opts, &mut consumed);
                for word in iter {
                    self.clear_unset_word(word, conditional, &mut end_opts, &mut consumed);
                }
            }
            return;
        };
        if second_val == "-f" {
            self.forget_f_unset(iter, conditional);
            return;
        }
        if second_val.starts_with('-') && second_val != "--" {
            return;
        }
        let mut consumed = Vec::new();
        let mut end_opts = second_val == "--";
        if !end_opts {
            self.clear_plain_unset(&second_val, conditional, &mut consumed);
        }
        for word in iter {
            self.clear_unset_word(word, conditional, &mut end_opts, &mut consumed);
        }
    }

    fn clear_plain_unset(&mut self, name: &str, _conditional: bool, consumed: &mut Vec<String>) {
        if !is_fn_name(name) {
            return;
        }
        if self.state.arrays.contains_key(name) && !consumed.iter().any(|item| item == name) {
            consumed.push(name.to_owned());
            return;
        }
        self.unset_function_name(name, true);
    }

    pub(super) fn ensure_isolated_snapshot(
        &mut self,
    ) -> Option<&mut super::super::frames::Group<'a>> {
        let needs = self.frames.iter().rev().find_map(|frame| match frame {
            Frame::Group(group) if group.isolated => Some(group.saved_fns.is_none()),
            _ => None,
        });
        let snap = (needs == Some(true)).then(|| self.snapshot_fns());
        let group = self.frames.iter_mut().rev().find_map(|frame| match frame {
            Frame::Group(group) if group.isolated => Some(group.as_mut()),
            _ => None,
        })?;
        if let Some(snap) = snap {
            group.saved_fns = Some(snap);
        }
        Some(group)
    }

    pub(super) fn unset_function_name(&mut self, name: &str, conditional: bool) {
        if let Some(group) = self.ensure_isolated_snapshot() {
            if group.function.is_some() {
                let entry = group
                    .unset_fns
                    .entry(name.to_owned())
                    .or_insert(!conditional);
                *entry |= !conditional;
            }
        }
        let keep_enable =
            conditional && self.fn_may_enable_nounset(name, &mut rustc_hash::FxHashSet::default());
        if !conditional {
            self.live_functions.remove(name);
        }
        self.clear_function_inner(name, keep_enable);
    }

    fn fn_may_enable_nounset(
        &self,
        name: &str,
        visited: &mut rustc_hash::FxHashSet<String>,
    ) -> bool {
        if !visited.insert(name.to_owned()) {
            return false;
        }
        self.fn_nounset.get(name) == Some(&true)
            || self.fn_pending_calls.get(name).is_some_and(|calls| {
                calls
                    .iter()
                    .any(|call| self.fn_may_enable_nounset(&call.callee, visited))
            })
    }

    pub(super) fn unset_dynamic_functions(&mut self) {
        if let Some(group) = self.ensure_isolated_snapshot() {
            if group.function.is_some() {
                group.dynamic_fn_unset = true;
            }
        }
        self.fn_exits.clear();
        self.fn_nonempty.clear();
        self.fn_must_empty.clear();
        self.fn_nounset.retain(|_, &mut active| active);
    }

    pub(super) fn clear_function(&mut self, name: &str) {
        self.clear_function_inner(name, false);
    }

    fn clear_function_inner(&mut self, name: &str, keep_nounset: bool) {
        self.fn_exits.remove(name);
        self.fn_nonempty.remove(name);
        self.fn_must_empty.remove(name);
        self.fn_loop_jumps.remove(name);
        self.fn_unsets.remove(name);
        self.fn_dynamic_unsets.remove(name);
        if keep_nounset {
            if let Some((&key, _)) = self.active_functions.get_key_value(name) {
                self.fn_redirected.insert(key);
            }
        } else {
            self.active_functions.remove(name);
            self.fn_nounset.remove(name);
            self.fn_redirected.remove(name);
            self.fn_pending_calls.remove(name);
        }
    }
}
