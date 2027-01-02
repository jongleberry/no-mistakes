use super::{is_fn_name, quoted_array_expansion, static_word, Flow, Word};

impl<'a> Flow<'a> {
    pub(super) fn forget_f_unset<'w, 'b: 'w>(
        &mut self,
        iter: impl Iterator<Item = &'w Word<'b>>,
        conditional: bool,
    ) {
        let mut end_opts = false;
        for word in iter {
            if let Some(name) = static_word(word) {
                if !end_opts && name == "--" {
                    end_opts = true;
                    continue;
                }
                end_opts = true;
                if is_fn_name(&name) {
                    self.unset_function_name(&name, conditional);
                }
            } else if let Some(items) = quoted_array_expansion(word.raw)
                .and_then(|arr| self.state.static_elements.get(arr).cloned())
            {
                let had_end_opts = end_opts;
                end_opts = true;
                if (!had_end_opts && items.iter().any(|item| item.starts_with('-')))
                    || !items.iter().all(|item| is_fn_name(item))
                {
                    self.unset_dynamic_functions();
                } else {
                    for item in items {
                        self.unset_function_name(&item, conditional);
                    }
                }
            } else {
                end_opts = true;
                self.unset_dynamic_functions();
            }
        }
    }

    pub(super) fn clear_unset_word(
        &mut self,
        word: &Word<'_>,
        conditional: bool,
        end_opts: &mut bool,
        consumed: &mut Vec<String>,
    ) {
        if let Some(name) = static_word(word) {
            if !*end_opts && name == "--" {
                *end_opts = true;
                return;
            }
            *end_opts = true;
            self.clear_plain_unset(&name, conditional, consumed);
        } else if let Some(items) = quoted_array_expansion(word.raw)
            .and_then(|arr| self.state.static_elements.get(arr).cloned())
        {
            let had_end_opts = *end_opts;
            *end_opts = true;
            if !had_end_opts && items.iter().any(|item| item.starts_with('-')) {
                self.unset_dynamic_functions();
                return;
            }
            for item in items {
                self.clear_plain_unset(&item, conditional, consumed);
            }
        }
    }
}
