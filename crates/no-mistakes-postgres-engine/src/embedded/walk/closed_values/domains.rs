//! Keep one decision per binding, even when several projected fields are read.
use super::{unwrap_ts_wrappers, ScopeVisitor};
use crate::embedded::walk::domain_guards::DomainGuard;
use crate::fx::{FxHashMap, FxHashSet};
use derived::Vals;
use destructure::binding_names;
use no_mistakes_ts_facts::syntax_helpers::cooked_property_key_name;
use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, BinaryOperator, BindingIdentifier, BindingPattern,
    CallExpression, Declaration, Expression, ForOfStatement, ForStatementLeft, FormalParameter,
    IdentifierReference, ObjectPropertyKind, Program, Statement, TSLiteral, TSType, TSTypeQuery,
    TSTypeQueryExprName, TemplateLiteral, UnaryOperator, VariableDeclarator,
};
use std::sync::Arc;
mod arrays;
mod assigned;
mod column;
pub(in crate::embedded::walk) mod deferred;
mod derived;
mod destructure;
pub(super) mod export_trust;
mod filtered;
mod filters;
mod find;
pub mod imported;
mod key_guards;
mod loop_join;
mod missing;
mod pending_find;
mod refine;
mod row;
mod rows;
mod types;
mod uses;
use no_mistakes_ts_facts::derived_arrays::StrPart;
use row::{Row, Rows};
#[derive(Clone)]
struct Domain {
    id: u32,
    rows: Arc<Rows>,
    field: Option<String>,
    typed: bool,
    after: u32,
}
#[derive(Clone)]
struct RefinedDomain {
    domain: Domain,
    function_depth: usize,
}
#[derive(Default)]
pub(in crate::embedded::walk) struct Domains {
    loop_joins: FxHashMap<u32, String>,
    const_strings: FxHashMap<std::num::NonZeroU32, String>,
    // An entry proves the tuple shape. Its set lists fields widened by assertions.
    widened_fields: FxHashMap<String, FxHashSet<String>>,
    exported: FxHashSet<String>,
    trust_exports: bool,
    stable_locals: FxHashSet<u32>,
    filtered: FxHashMap<String, Vec<String>>,
    deferred: deferred::Deferred,
    import_names: FxHashSet<String>,
    arrays: FxHashMap<String, Arc<Rows>>,
    frames: Vec<FxHashMap<String, Domain>>,
    // Narrowed key domains apply only after the guard that proves them. The
    // declared binding stays underneath for reads the guard does not dominate.
    refinements: FxHashMap<usize, FxHashMap<String, RefinedDomain>>,
    refinement_conflicts: FxHashMap<usize, FxHashSet<String>>,
    guards: FxHashMap<u32, u32>,
    // Why a derived array is not a closed set, named by its callback.
    reasons: FxHashMap<String, String>,
    pub(in crate::embedded::walk) domain_guards: Vec<DomainGuard>,
    // The evaluated rows of every closed module-level const array.
    values: Vals,
    module_const_strings: FxHashMap<String, String>,
    reassigned: assigned::Assigned,
    missing: Vec<FxHashMap<String, String>>,
}
impl Domains {
    pub(super) fn push(&mut self) {
        self.deferred.aliases.push(Default::default());
        self.deferred.bindings.push(Default::default());
        self.frames.push(Default::default());
        self.missing.push(Default::default());
    }
    pub(super) fn pop(&mut self) {
        self.deferred.aliases.pop();
        self.deferred.bindings.pop();
        self.frames.pop();
        self.missing.pop();
        // The scope index is reused by the next sibling, so its refinements go with it.
        let popped = self.frames.len();
        self.refinements.remove(&popped);
        self.refinement_conflicts.remove(&popped);
    }
}
pub(in crate::embedded::walk) struct Column {
    pub id: u32,
    pub count: usize,
    pub values: Vec<String>,
    pub deferred: Option<Vec<Vec<StrPart>>>,
    pub allow_empty: bool,
    pub typed: bool,
}

impl ScopeVisitor<'_> {
    fn domains(&self) -> &Domains {
        &self.literal_objects.closed.domains
    }
    fn domain_scope(&self, name: &str) -> Option<usize> {
        self.scopes.iter().rposition(|s| s.contains_key(name))
    }
    fn array_rows(&self, name: &str) -> Option<Arc<Rows>> {
        if !self.function_scopes.is_empty() && self.domains().exported.contains(name) {
            return None;
        }
        matches!(self.domain_scope(name), None | Some(0))
            .then(|| self.domains().arrays.get(name).cloned())?
    }
    /// `list.map(pure).join('sep')` over a closed module-level array, as text.
    pub(in crate::embedded::walk) fn closed_join(
        &self,
        call: &oxc_ast::ast::CallExpression<'_>,
    ) -> Option<String> {
        if let Some(text) = self.domains().loop_joins.get(&call.span.start) {
            return Some(text.clone());
        }
        let domains = self.domains();
        let in_function = !self.function_scopes.is_empty();
        let call_start = call.span.start;
        derived::join_text(
            call,
            &domains.values,
            &domains.module_const_strings,
            self.source,
            &|name| {
                !domains.reassigned.is_module_binding(name, call_start)
                    || (in_function && domains.exported.contains(name))
            },
        )
    }
    fn domain_bind(&mut self, name: &str, domain: Domain) {
        if let Some(frame) = self.literal_objects.closed.domains.frames.last_mut() {
            frame.insert(name.to_owned(), domain);
        }
    }
    pub(in crate::embedded::walk) fn bind_domain_loop(&mut self, stmt: &ForOfStatement<'_>) {
        let ForStatementLeft::VariableDeclaration(decl) = &stmt.left else {
            return;
        };
        let [item] = decl.declarations.as_slice() else {
            return;
        };
        let rows = match unwrap_ts_wrappers(&stmt.right) {
            Expression::Identifier(xs) => {
                let Some(rows) = self.array_rows(xs.name.as_str()) else {
                    let reason = self.unclosed(xs.name.as_str());
                    for name in binding_names(&item.id) {
                        self.missing_domain(name, destructure::failure(&item.id, name, &reason));
                    }
                    return;
                };
                rows
            }
            // Inline strings cannot escape by reference. Objects need the named array use scan.
            Expression::ArrayExpression(array)
                if array
                    .elements
                    .iter()
                    .all(|element| matches!(element, ArrayExpressionElement::StringLiteral(_))) =>
            {
                let Some((rows, _)) = rows::rows(array, &self.literal_objects.closed.domains)
                else {
                    return;
                };
                Arc::new(rows)
            }
            _ => return,
        };
        if !decl.kind.is_const() || stmt.r#await {
            return;
        }
        let domain = Domain {
            id: stmt.span.start,
            rows,
            field: None,
            typed: false,
            after: 0,
        };
        self.bind_row_pattern(&item.id, domain);
    }
    fn bind_row_pattern(&mut self, pattern: &BindingPattern<'_>, domain: Domain) {
        match pattern {
            BindingPattern::BindingIdentifier(binding) => {
                self.domain_bind(binding.name.as_str(), domain);
            }
            BindingPattern::ObjectPattern(pattern) => self.bind_pattern_fields(pattern, &domain),
            _ => {}
        }
    }
}
