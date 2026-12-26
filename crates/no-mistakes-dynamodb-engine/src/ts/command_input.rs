//! Applies the properties of a command input in source order.

use super::expr::{apply_structured_field, reset_fact_fields};
use super::literals::ObjectEntry;
use super::scalar_fields::apply_scalar_field;
use crate::fact_merge::merge_facts;
use crate::facts::{DynamoOperationFact, StaticValue};
use std::collections::BTreeSet;

#[derive(Clone, PartialEq)]
pub(super) struct CommandInput {
    fact: DynamoOperationFact,
    written_attrs: BTreeSet<String>,
    has_dynamic_write_shape: bool,
}

impl CommandInput {
    pub(super) fn new(fact: DynamoOperationFact) -> Self {
        Self {
            fact,
            written_attrs: BTreeSet::new(),
            has_dynamic_write_shape: false,
        }
    }

    pub(super) fn apply(&mut self, entries: Vec<ObjectEntry>) {
        for entry in entries {
            match entry {
                ObjectEntry::DynamicSpread => {
                    self.fact.unresolved_builder = true;
                    self.has_dynamic_write_shape = true;
                    reset_fact_fields(&mut self.fact, &mut self.written_attrs);
                }
                ObjectEntry::Choice(alternatives) => self.apply_choice(alternatives),
                ObjectEntry::Prop(key, val) => {
                    if !apply_scalar_field(key.as_str(), &val, &mut self.fact) {
                        apply_structured_field(
                            key.as_str(),
                            val,
                            &mut self.fact,
                            &mut self.written_attrs,
                            &mut self.has_dynamic_write_shape,
                        );
                    }
                }
            }
        }
    }

    fn apply_choice(&mut self, alternatives: Vec<Vec<ObjectEntry>>) {
        let before = self.clone();
        let paths = alternatives.into_iter().map(|entries| {
            let mut path = before.clone();
            path.apply(entries);
            path
        });
        if let Some(joined) = paths.reduce(Self::join) {
            *self = joined;
        }
    }

    fn join(mut self, other: Self) -> Self {
        if self == other {
            return self;
        }
        let (a, b) = (&self.fact, &other.fact);
        let mut fact = merge_facts(a, b);
        // A field that the paths disagree on is as unresolved as a dynamic one.
        fact.unresolved_builder |= a.table != b.table
            || a.index_name != b.index_name
            || a.key_condition_expression != b.key_condition_expression;
        if self.written_attrs != other.written_attrs
            || self.has_dynamic_write_shape != other.has_dynamic_write_shape
            || a.written_string_attributes != b.written_string_attributes
        {
            self.has_dynamic_write_shape = true;
            self.written_attrs.clear();
            fact.written_string_attributes.clear();
        }
        self.fact = fact;
        self
    }

    pub(super) fn finish(self) -> DynamoOperationFact {
        let mut fact = self.fact;
        if !self.has_dynamic_write_shape
            && !self.written_attrs.is_empty()
            && fact.operation.is_single_keyed()
        {
            fact.written_attributes = StaticValue::Known(self.written_attrs);
        }
        fact
    }
}
