use super::nested::JoinOutput;
use crate::fx::{FxHashMap, FxHashSet};
use sqlparser::ast::{Expr, TableFactor};

#[derive(Default)]
pub(in super::super) struct Scope {
    pub(in super::super) unqualified_columns: std::collections::BTreeSet<String>,
    pub(in super::super) candidates: Vec<usize>,
    pub(in super::super) join_outputs: FxHashMap<String, JoinOutput>,
    pub(in super::super) nested_joins: FxHashMap<*const TableFactor, Scope>,
    pub(in super::super) preceding: FxHashMap<*const TableFactor, Scope>,
    pub(in super::super) physical_inputs: Vec<PhysicalInput>,
    pub(in super::super) bindings: FxHashMap<String, Option<usize>>,
    pub(in super::super) group_names: FxHashSet<*const Expr>,
    pub(in super::super) output_aliases: FxHashSet<String>,
    pub(in super::super) inputs: usize,
    pub(in super::super) known_inputs: usize,
    pub(in super::super) known_columns: FxHashSet<String>,
}

#[derive(Clone)]
pub(in super::super) struct PhysicalInput {
    pub(in super::super) candidate: Option<usize>,
    pub(in super::super) relation: String,
    pub(in super::super) renamed: bool,
}

impl Scope {
    pub(super) fn save_prefix(&mut self, factor: &TableFactor) {
        let prefix = Self {
            candidates: self.candidates.clone(),
            join_outputs: self.join_outputs.clone(),
            physical_inputs: self.physical_inputs.clone(),
            bindings: self.bindings.clone(),
            inputs: self.inputs,
            known_inputs: self.known_inputs,
            known_columns: self.known_columns.clone(),
            ..Self::default()
        };
        self.preceding.insert(std::ptr::from_ref(factor), prefix);
    }
}
