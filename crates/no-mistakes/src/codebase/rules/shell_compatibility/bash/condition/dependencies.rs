use super::super::super::lex::{assignment, command_words, Word};
use super::super::assign::{has_expansion, single_word};
use super::super::case_unset::extract_single_var;
use super::arithmetic_words::{
    named_length_expansion, visit_arithmetic, visit_variable_test_subscripts,
};
use super::vars::{arith_body, collect_arithmetic_reads, is_arith_cmp, scan_arith_writes};
use crate::codebase::command_lex::heredoc::unquote_bash_word;
use crate::fx::{FxHashMap, FxHashSet};

mod declarations;

// A name can have different values on different paths. Union literal candidates
// so changes to any possible arithmetic dependency invalidate the guard.
#[derive(Default)]
pub(in super::super) struct ArithmeticValues {
    references: FxHashMap<String, FxHashSet<String>>,
    writes: FxHashMap<String, FxHashSet<String>>,
    opaque: FxHashSet<String>,
}

impl ArithmeticValues {
    pub fn record_command(&mut self, words: &[Word<'_>]) {
        let mut words = command_words(words).peekable();
        while let Some(word) = words.next_if(|word| assignment(word.raw).is_some()) {
            self.record(word);
        }
        let Some(head) = words.next() else { return };
        if matches!(
            head.raw,
            "declare" | "typeset" | "local" | "readonly" | "export"
        ) {
            self.record_declarations(words, matches!(head.raw, "declare" | "typeset" | "local"));
        }
    }

    fn record(&mut self, word: &Word<'_>) {
        if word.array_literal.is_some() {
            return;
        }
        self.record_value(word.raw, None);
    }

    fn record_value(&mut self, raw: &str, decoded_expansion: Option<bool>) {
        let Some((name, append)) = assignment(raw) else {
            return;
        };
        let Some((_, rhs)) = raw.split_once('=') else {
            return;
        };
        if append || decoded_expansion.unwrap_or_else(|| has_expansion(rhs)) {
            self.opaque.insert(name.to_owned());
            return;
        }
        let decoded_value;
        let value = if decoded_expansion.is_some() {
            rhs
        } else {
            let Some(value) = literal_word(rhs) else {
                return;
            };
            decoded_value = value;
            &decoded_value
        };
        let mut referenced = FxHashSet::default();
        collect_arithmetic_reads(value, &mut referenced);
        if !referenced.is_empty() {
            self.references
                .entry(name.to_owned())
                .or_default()
                .extend(referenced);
        }
        scan_arith_writes(value, &mut |written| {
            self.writes
                .entry(name.to_owned())
                .or_default()
                .insert(written.to_owned());
        });
    }

    fn blocks_correlation(&self, referenced: &FxHashSet<String>) -> bool {
        referenced
            .iter()
            .any(|name| self.writes.contains_key(name) || self.opaque.contains(name))
    }

    pub fn written_by(&self, words: &[Word<'_>], mut on_write: impl FnMut(Option<&str>)) {
        let mut refs = FxHashSet::default();
        if command_words(words)
            .next()
            .is_some_and(|word| matches!(word.raw, "!" | "[[" | "[" | "test"))
        {
            let arguments: Vec<_> = command_words(words).collect();
            if visit_variable_test_subscripts(&arguments, |expr| {
                collect_arithmetic_reads(expr, &mut refs)
            }) {
                on_write(None);
            }
        }
        if self.writes.is_empty() && self.opaque.is_empty() {
            return;
        }
        visit_arithmetic(words, &mut |_| {}, |expr, _| {
            collect_arithmetic_reads(expr, &mut refs)
        });
        self.emit_writes(refs, on_write);
    }

    pub fn inline_written_by(&self, word: &Word<'_>, on_write: impl FnMut(Option<&str>)) {
        if self.writes.is_empty() && self.opaque.is_empty() {
            return;
        }
        let mut refs = FxHashSet::default();
        super::arith::scan_inline_arith_writes(word.raw, &mut |_| {}, |expr, _| {
            collect_arithmetic_reads(expr, &mut refs);
        });
        self.emit_writes(refs, on_write);
    }

    fn emit_writes(&self, mut refs: FxHashSet<String>, mut on_write: impl FnMut(Option<&str>)) {
        self.expand_names(&mut refs);
        if refs.iter().any(|name| self.opaque.contains(name)) {
            on_write(None);
        }
        for name in refs {
            if let Some(writes) = self.writes.get(&name) {
                for name in writes {
                    on_write(Some(name));
                }
            }
        }
    }

    pub fn expand_dependencies(
        &self,
        words: &[&Word<'_>],
        referenced: &mut FxHashSet<String>,
    ) -> bool {
        let mut arithmetic = FxHashSet::default();
        let mut opaque_operand = false;
        for (index, word) in words.iter().enumerate() {
            if let Some(expr) = arith_body(word.raw) {
                collect_arithmetic_reads(expr, &mut arithmetic);
            } else if is_arith_cmp(word.raw) {
                for operand in [
                    index.checked_sub(1).and_then(|i| words.get(i)),
                    words.get(index + 1),
                ]
                .into_iter()
                .flatten()
                {
                    if named_length_expansion(operand.raw) {
                        continue;
                    }
                    opaque_operand |=
                        has_expansion(operand.raw) && extract_single_var(operand.raw).is_none();
                    let value = literal_word(operand.raw);
                    collect_arithmetic_reads(
                        value.as_deref().unwrap_or(operand.raw),
                        &mut arithmetic,
                    );
                }
            }
        }
        for word in words {
            super::arith::scan_inline_arith_writes(word.raw, &mut |_| {}, |subscript, _| {
                collect_arithmetic_reads(subscript, &mut arithmetic);
            });
        }
        opaque_operand |= visit_variable_test_subscripts(words, |subscript| {
            collect_arithmetic_reads(subscript, &mut arithmetic);
        });
        self.expand_names(&mut arithmetic);
        let blocks_correlation = opaque_operand || self.blocks_correlation(&arithmetic);
        referenced.extend(arithmetic);
        blocks_correlation
    }
    fn expand_names(&self, referenced: &mut FxHashSet<String>) {
        let mut pending: Vec<_> = referenced.iter().cloned().collect();
        while let Some(name) = pending.pop() {
            if let Some(dependencies) = self.references.get(&name) {
                for dependency in dependencies {
                    if referenced.insert(dependency.clone()) {
                        pending.push(dependency.clone());
                    }
                }
            }
        }
    }
}

pub(super) fn literal_word(raw: &str) -> Option<String> {
    if raw.contains("$'") {
        unquote_bash_word(raw)
    } else {
        single_word(raw)
    }
}
