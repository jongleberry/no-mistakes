use super::super::Collector;
use super::choices::{Choice, Choices};
use oxc_ast::ast::Expression;

mod key;
use key::{compare_keys, KeyRelation};

pub(super) enum BranchOutcome {
    Forced(bool),
    Both,
    Uncomparable,
}

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn compare_condition(
        &self,
        test: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
    ) -> BranchOutcome {
        if choices.is_empty() {
            return BranchOutcome::Both;
        }
        let inner = self.comparable_choice(Choice::new(test, true));
        let mut saw_uncomparable = inner.is_none();
        for known in choices.iter() {
            let Some((known_key, known_taken)) = self.comparable_choice(*known) else {
                saw_uncomparable = true;
                continue;
            };
            let Some((inner_key, inner_taken)) = &inner else {
                continue;
            };
            match compare_keys(&known_key, known_taken, inner_key, *inner_taken) {
                KeyRelation::Forced(val) => return BranchOutcome::Forced(val),
                KeyRelation::Uncomparable => saw_uncomparable = true,
                KeyRelation::Independent => {}
            }
        }
        if saw_uncomparable {
            BranchOutcome::Uncomparable
        } else {
            BranchOutcome::Both
        }
    }
}
