use super::super::super::lex::{command_words, Word};
use super::super::assign::{array_assignment, has_expansion, single_word};
use super::super::case_unset::extract_single_var;
use super::arithmetic_words::{
    binary_comparison, named_length_expansion, numeric_assignment, visit_arithmetic,
    visit_variable_test_subscripts,
};
use super::vars::{arith_body, collect_arithmetic_reads, scan_arith_writes};
use crate::command_lex::heredoc::unquote_bash_word;
use rustc_hash::{FxHashMap, FxHashSet};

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
        while let Some(word) = words.next_if(|word| array_assignment(word.raw).is_some()) {
            self.record_value(word, None);
        }
        let Some(head) = words.next() else { return };
        if matches!(
            head.raw,
            "declare" | "typeset" | "local" | "readonly" | "export"
        ) {
            self.record_declarations(words, matches!(head.raw, "declare" | "typeset" | "local"));
        }
    }

    fn record_value(&mut self, word: &Word<'_>, decoded: Option<&str>) {
        let raw = decoded.unwrap_or(word.raw);
        let Some((name, append)) = array_assignment(raw) else {
            return;
        };
        let possible_elements = word
            .array_literal
            .is_some_and(|literal| literal || word.array_dynamic || !word.array_copies.is_empty());
        if append || possible_elements || raw[name.len()..].starts_with('[') {
            self.opaque.insert(name.to_owned());
            return;
        }
        if has_expansion(word.raw) {
            if !numeric_assignment(word.raw) {
                self.opaque.insert(name.to_owned());
            }
            return;
        }
        let rhs = &raw[name.len() + 1..];
        let decoded_value;
        let value = if decoded.is_some() {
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
            if let Some(written) = written {
                self.writes
                    .entry(name.to_owned())
                    .or_default()
                    .insert(written.to_owned());
            } else {
                self.opaque.insert(name.to_owned());
            }
        });
    }

    fn blocks_correlation(&self, referenced: &FxHashSet<String>) -> bool {
        referenced
            .iter()
            .any(|name| self.writes.contains_key(name) || self.opaque.contains(name))
    }

    pub fn written_by(&self, words: &[Word<'_>], on_write: impl FnMut(Option<&str>)) {
        if self.writes.is_empty() && self.opaque.is_empty() {
            return;
        }
        let mut refs = FxHashSet::default();
        visit_arithmetic(words, &mut |_| {}, |expr, _| {
            collect_arithmetic_reads(expr, &mut refs);
        });
        self.emit_writes(refs, on_write);
    }

    pub fn inline_written_by(&self, word: &Word<'_>, mut on_write: impl FnMut(Option<&str>)) {
        self.inline_written_by_with_offsets(word, |_, name| on_write(name));
    }

    pub fn inline_written_by_with_offsets<'a>(
        &'a self,
        word: &Word<'_>,
        mut on_write: impl FnMut(usize, Option<&'a str>),
    ) {
        if self.writes.is_empty() && self.opaque.is_empty() {
            return;
        }
        super::arith::scan_inline_arith_writes_with_offsets(
            word.raw,
            &word.comment_ranges,
            &mut |_, _| {},
            |offset, expr, _| {
                let mut refs = FxHashSet::default();
                collect_arithmetic_reads(expr, &mut refs);
                self.emit_writes(refs, |name| on_write(offset, name));
            },
        );
    }

    fn emit_writes<'a>(
        &'a self,
        mut refs: FxHashSet<String>,
        mut on_write: impl FnMut(Option<&'a str>),
    ) {
        self.expand_names(&mut refs);
        if refs.iter().any(|name| self.opaque.contains(name)) {
            on_write(None);
        }
        for name in refs
            .iter()
            .filter_map(|name| self.writes.get(name))
            .flatten()
        {
            on_write(Some(name));
        }
    }

    pub fn expand_dependencies(
        &self,
        words: &[&Word<'_>],
        referenced: &mut FxHashSet<String>,
    ) -> bool {
        let mut arithmetic = FxHashSet::default();
        let mut opaque_operand = false;
        for expr in words.iter().filter_map(|word| arith_body(word.raw)) {
            collect_arithmetic_reads(expr, &mut arithmetic);
        }
        let double_bracket = words
            .iter()
            .find(|w| w.raw != "!")
            .is_some_and(|w| w.raw == "[[");
        for triple in words.windows(3).filter(|_| double_bracket) {
            if !binary_comparison(triple[0].raw, triple[1].raw, triple[2].raw) {
                continue;
            }
            for operand in [triple[0], triple[2]] {
                if named_length_expansion(operand.raw) {
                    continue;
                }
                opaque_operand |=
                    has_expansion(operand.raw) && extract_single_var(operand.raw).is_none();
                let value = literal_word(operand.raw);
                collect_arithmetic_reads(value.as_deref().unwrap_or(operand.raw), &mut arithmetic);
            }
        }
        for word in words {
            super::arith::scan_inline_arith_writes(
                word.raw,
                &word.comment_ranges,
                &mut |_| {},
                |subscript, _| {
                    collect_arithmetic_reads(subscript, &mut arithmetic);
                },
            );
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
            for dep in self.references.get(&name).into_iter().flatten() {
                if referenced.insert(dep.clone()) {
                    pending.push(dep.clone());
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
