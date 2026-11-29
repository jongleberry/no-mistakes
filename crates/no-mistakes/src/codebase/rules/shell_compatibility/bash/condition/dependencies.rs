use super::super::super::lex::{assignment, command_words, Word};
use super::super::assign::single_word;
use super::arithmetic_words::{visit_arithmetic, visit_variable_test_subscripts};
use super::vars::{arith_body, collect_identifiers, is_arith_cmp, scan_arith_writes};
use crate::fx::{FxHashMap, FxHashSet};

// A name can have different values on different paths. Union literal candidates
// so changes to any possible arithmetic dependency invalidate the guard.
#[derive(Default)]
pub(in super::super) struct ArithmeticValues {
    references: FxHashMap<String, FxHashSet<String>>,
    writes: FxHashMap<String, FxHashSet<String>>,
    appended: FxHashSet<String>,
}

impl ArithmeticValues {
    pub fn record_command(&mut self, words: &[Word<'_>]) {
        let mut words = command_words(words).peekable();
        while let Some(word) = words.next_if(|word| assignment(word.raw).is_some()) {
            self.record(word);
        }
        if words.next().is_some_and(|head| {
            matches!(
                head.raw,
                "declare" | "typeset" | "local" | "readonly" | "export"
            )
        }) {
            for word in words {
                self.record(word);
            }
        }
    }

    fn record(&mut self, word: &Word<'_>) {
        if word.array_literal.is_some() {
            return;
        }
        let Some((name, append)) = assignment(word.raw) else {
            return;
        };
        if append {
            self.appended.insert(name.to_owned());
            return;
        }
        let Some((_, rhs)) = word.raw.split_once('=') else {
            return;
        };
        let Some(value) = single_word(rhs) else {
            return;
        };
        let mut referenced = FxHashSet::default();
        collect_identifiers(&value, &mut referenced);
        if !referenced.is_empty() {
            self.references
                .entry(name.to_owned())
                .or_default()
                .extend(referenced);
            scan_arith_writes(&value, &mut |written| {
                self.writes
                    .entry(name.to_owned())
                    .or_default()
                    .insert(written.to_owned());
            });
        }
    }

    pub fn blocks_correlation(&self, referenced: &FxHashSet<String>) -> bool {
        referenced
            .iter()
            .any(|name| self.writes.contains_key(name) || self.appended.contains(name))
    }

    pub fn written_by(&self, words: &[Word<'_>], mut on_write: impl FnMut(&str)) {
        if self.writes.is_empty() {
            return;
        }
        let mut refs = FxHashSet::default();
        visit_arithmetic(words, &mut |_| {}, |expr, _| {
            collect_identifiers(expr, &mut refs)
        });
        let arguments: Vec<_> = command_words(words).collect();
        visit_variable_test_subscripts(&arguments, |expr| collect_identifiers(expr, &mut refs));
        self.expand_names(&mut refs);
        for name in refs {
            if let Some(writes) = self.writes.get(&name) {
                for name in writes {
                    on_write(name);
                }
            }
        }
    }

    pub fn expand_dependencies(
        &self,
        words: &[&Word<'_>],
        referenced: &mut FxHashSet<String>,
    ) -> bool {
        let mut arithmetic = false;
        for (index, word) in words.iter().enumerate() {
            if let Some(expr) = arith_body(word.raw) {
                collect_identifiers(expr, referenced);
                arithmetic = true;
            } else if is_arith_cmp(word.raw) {
                for operand in [
                    index.checked_sub(1).and_then(|i| words.get(i)),
                    words.get(index + 1),
                ]
                .into_iter()
                .flatten()
                {
                    collect_identifiers(operand.raw, referenced);
                }
                arithmetic = true;
            }
        }
        visit_variable_test_subscripts(words, |subscript| {
            collect_identifiers(subscript, referenced);
            arithmetic = true;
        });
        if arithmetic {
            self.expand_names(referenced);
        }
        arithmetic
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
