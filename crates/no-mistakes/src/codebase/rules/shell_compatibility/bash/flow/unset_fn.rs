use super::{
    super::{
        super::lex::Word,
        assign::{has_expansion, single_word},
        frames::Frame,
    },
    Flow,
};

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
    pub(super) fn track_function_builtins(&mut self, words: &[&Word<'_>], conditional: bool) {
        if let [head, option, operands @ ..] = words {
            if head.raw == "readonly" && option.raw == "-f" {
                if !conditional
                    && self.frames.is_empty()
                    && !self.live_functions.contains_key("readonly")
                {
                    self.readonly_functions.extend(
                        operands
                            .iter()
                            .filter_map(|word| static_word(word))
                            .filter(|name| is_fn_name(name))
                            .filter_map(|name| self.live_functions.get_key_value(name.as_str()))
                            .map(|(&name, _)| name),
                    );
                }
                return;
            }
        }
        self.forget_function_unset(words, conditional);
    }
    fn forget_function_unset(&mut self, words: &[&Word<'_>], conditional: bool) {
        let mut iter = words
            .iter()
            .copied()
            .filter(|word| !word.redirect)
            .peekable();
        let mut explicit_builtin = false;
        while iter.next_if(|word| word.raw == "builtin").is_some() {
            explicit_builtin = true;
            iter.next_if(|word| word.raw == "--");
        }
        if iter.next().is_none_or(|word| word.raw != "unset")
            || (!explicit_builtin && self.active_functions.contains_key("unset"))
        {
            return;
        }
        let mut functions = false;
        let mut variables = false;
        let mut namerefs = false;
        while let Some(flags) = iter.peek().and_then(|word| static_word(word)) {
            if flags == "--" {
                iter.next();
                break;
            }
            let Some(flags) = flags.strip_prefix('-').filter(|flags| !flags.is_empty()) else {
                break;
            };
            for flag in flags.bytes() {
                match flag {
                    b'f' => functions = true,
                    b'v' => variables = true,
                    b'n' => namerefs = true,
                    _ => return,
                }
            }
            iter.next();
        }
        if variables || (namerefs && !functions) {
            return;
        }
        let mut consumed = Vec::new();
        for word in iter {
            match static_word(word) {
                Some(name) if functions && is_fn_name(&name) => {
                    self.unset_function_name(&name, conditional);
                }
                Some(name) if !functions => {
                    self.clear_plain_unset(&name, conditional, &mut consumed)
                }
                None if functions => self.unset_dynamic_functions(),
                _ => {}
            }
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
        if self.readonly_functions.contains(name) {
            return;
        }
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
            conditional && self.fn_may_enable_nounset(name, &mut crate::fx::FxHashSet::default());
        if !conditional {
            self.live_functions.remove(name);
        }
        self.clear_function_inner(name, keep_enable);
    }

    fn fn_may_enable_nounset(
        &self,
        name: &str,
        visited: &mut crate::fx::FxHashSet<String>,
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
