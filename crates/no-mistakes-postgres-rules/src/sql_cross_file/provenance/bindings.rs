use super::{Facts, Graph, Path, SqlCall, ValueExpression};
use no_mistakes_ts_facts::extract::{IdentifierAssignment, ValueBinding, ValueFlowFacts};

mod assignments;
mod closed_types;
mod flow;
mod identifier_locals;
mod name_index;
mod parameters;
mod rows;
pub use closed_types::literal_array;

use no_mistakes_ts_facts::fx::{fx_map, FxHashMap, FxHashSet};
type RowMemberKey<'a> = (&'a Path, usize, &'a str, &'a str);
type AssignmentIndex<'a> = FxHashMap<(&'a Path, usize, &'a str), Vec<&'a IdentifierAssignment>>;
type HelperProof<'a> = dyn Fn(&Bindings<'_>, &Path, &ValueExpression) -> bool + 'a;
/// Borrowed syntactic indexes; neither value resolution nor another graph.
pub struct Bindings<'a> {
    helper_proof: Option<Box<HelperProof<'a>>>,
    pub(super) identifier_returns: Option<&'a super::IdentifierReturns>,
    pub(super) numeric_parameter_bounds_only: bool,
    pub(super) collection_safety: std::cell::RefCell<FxHashMap<(std::path::PathBuf, String), bool>>,
    pub(super) trusted_tags: &'a [no_mistakes_postgres_engine::TrustedSqlTag],
    pub routes: super::super::graph::RegistryRoutes<'a>,
    pub(super) facts: &'a dyn Facts,
    pub(super) graph: Option<&'a dyn Graph>,
    values: FxHashMap<(&'a Path, usize, &'a str), Vec<&'a ValueBinding>>,
    assignments: std::sync::OnceLock<AssignmentIndex<'a>>,
    finite_tuples: std::sync::OnceLock<FxHashMap<&'a Path, FxHashSet<&'a str>>>,
    finite_const_objects: std::sync::OnceLock<FxHashMap<&'a Path, FxHashSet<&'a str>>>,
    parameters: std::sync::OnceLock<parameters::ParameterIndex<'a>>,
    names: std::sync::OnceLock<name_index::NameIndex<'a>>,
    calls: FxHashMap<&'a Path, FxHashSet<(u32, u32)>>,
    overwrites: FxHashMap<RowMemberKey<'a>, FxHashSet<(u32, u32)>>,
    iterations: FxHashMap<(&'a Path, usize, &'a str), Vec<&'a ValueBinding>>,
    /// Declarations of the identifier locals added to `values`.
    identifier_locals: FxHashSet<(&'a Path, usize, &'a str, u32)>,
}
impl<'a> Bindings<'a> {
    pub fn with_helper_proof(
        mut self,
        proof: impl Fn(&Bindings<'_>, &Path, &ValueExpression) -> bool + 'a,
    ) -> Self {
        self.helper_proof = Some(Box::new(proof));
        self
    }

    pub(super) fn helper_proven(&self, file: &Path, value: &ValueExpression) -> bool {
        self.helper_proof
            .as_ref()
            .is_some_and(|proof| proof(self, file, value))
    }

    pub fn with_trusted_tags(
        mut self,
        tags: &'a [no_mistakes_postgres_engine::TrustedSqlTag],
    ) -> Self {
        self.trusted_tags = tags;
        self
    }
    pub fn new(facts: &'a dyn Facts) -> Self {
        let mut result = Self {
            facts,
            helper_proof: None,
            identifier_returns: None,
            numeric_parameter_bounds_only: false,
            collection_safety: Default::default(),
            trusted_tags: &[],
            graph: None,
            routes: super::super::graph::RegistryRoutes::new(facts),
            calls: fx_map(),
            values: fx_map(),
            assignments: Default::default(),
            finite_tuples: Default::default(),
            finite_const_objects: Default::default(),
            parameters: Default::default(),
            names: Default::default(),
            iterations: fx_map(),
            identifier_locals: Default::default(),
            overwrites: fx_map(),
        };
        for file in facts.graph_file_universe() {
            let Some(ts) = facts.get_ts_facts(file) else {
                continue;
            };
            result.add(file, ts.value_flow);
        }
        for values in result
            .values
            .values_mut()
            .chain(result.iterations.values_mut())
        {
            values.sort_by_key(|binding| binding.declared_at);
        }
        result
    }
    pub fn with_graph(mut self, graph: &'a dyn Graph) -> Self {
        self.graph = Some(graph);
        self
    }
    pub fn with_calls(facts: &'a dyn Facts, calls: &'a [SqlCall<'_>]) -> Self {
        let mut index = Self::new(facts);
        for call in calls {
            index.calls.entry(&call.file).or_default().insert(call.span);
        }
        index
    }
    fn add(&mut self, file: &'a Path, flow: &'a ValueFlowFacts) {
        for binding in &flow.bindings {
            self.values
                .entry((file, binding.scope, &binding.name))
                .or_default()
                .push(binding);
        }
        for (start, end, scope, name, member) in &flow.row_literal_overwrites {
            self.overwrites
                .entry((file, *scope, name, member))
                .or_default()
                .insert((*start, *end));
        }
        for binding in &flow.iteration_bindings {
            self.iterations
                .entry((file, binding.scope, &binding.name))
                .or_default()
                .push(binding);
        }
    }
    pub fn value(
        &self,
        file: &Path,
        scope: usize,
        name: &str,
        at: u32,
    ) -> Option<&'a ValueBinding> {
        let values = self.values.get(&(file, scope, name))?;
        let index = values.partition_point(|value| value.declared_at <= at);
        let binding = *values.get(index.checked_sub(1)?)?;
        binding
            .invalidated_at
            .is_none_or(|write| write > at)
            .then_some(binding)
    }
    pub fn env_alias(&self, file: &Path, scope: usize, name: &str, at: u32) -> bool {
        let Some(binding) = self.value(file, scope, name, at) else {
            return false;
        };
        self.env(file, &binding.value, &[]).is_some()
    }
    pub(super) fn env(
        &self,
        file: &Path,
        value: &ValueExpression,
        members: &[String],
    ) -> Option<String> {
        self.search_env(file, value, members, &mut super::search::Search::default())
    }
}

#[cfg(test)]
#[path = "bindings/reassigned_identifier_tests.rs"]
mod reassigned_identifier_tests;

#[cfg(test)]
#[path = "bindings/assignment_scalar_tests.rs"]
mod assignment_scalar_tests;

#[cfg(test)]
#[path = "bindings/assignment_initializers_tests.rs"]
mod assignment_initializers_tests;

#[cfg(test)]
#[path = "bindings/assignment_boundary_fixture_tests.rs"]
mod assignment_boundary_fixture_tests;

#[cfg(test)]
#[path = "bindings/coverage_boundary_tests.rs"]
mod coverage_boundary_tests;
