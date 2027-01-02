use super::super::resolve::functions::provenance::RecoveredSql;
use super::super::ScopeVisitor;
use super::{combine, Recovered, ValueKind};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentOperator, CallExpression, Expression, VariableDeclarator,
};

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn set_variants(
        &mut self,
        name: &str,
        variants: Option<Vec<Recovered>>,
        variants_limit: bool,
    ) {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(binding) = scope.get_mut(name) {
                binding.variants = variants;
                binding.variants_limit = variants_limit;
                return;
            }
        }
    }
    pub(in crate::embedded::walk) fn initialize_variants(
        &mut self,
        declaration: &VariableDeclarator<'_>,
        variants: Option<Vec<Recovered>>,
        variants_limit: bool,
    ) {
        if self.head_calls_only {
            return;
        }
        // Stored typed-helper results alias a mutable caller builder. Its
        // current SQL cannot become a snapshot for a later execution.
        let variants = if declaration.init.as_ref().is_some_and(|init| {
            super::helper_alias::contains(self, init)
                && !(self.declaring_plain_const && super::helper_alias::tracked_result(self, init))
        }) {
            None
        } else {
            variants
        };
        if let (oxc_ast::ast::BindingPattern::ObjectPattern(_), Some(init)) =
            (&declaration.id, &declaration.init)
        {
            if self.bind_returned_fields(&declaration.id, init).is_none() {
                self.bind_projected_builder(&declaration.id, init);
            }
        }
        if let oxc_ast::ast::BindingPattern::BindingIdentifier(id) = &declaration.id {
            let variants = super::template::clauses::observe_const(
                self,
                id.name.as_str(),
                declaration.init.as_ref(),
                variants.as_deref(),
            )
            .or(variants);
            let (variants, variants_limit) = if variants.is_some() {
                (variants, variants_limit)
            } else {
                let (listed, listed_limit) =
                    crate::embedded::forms_limit::capture(|| self.declared_list(declaration));
                (listed, variants_limit || listed_limit)
            };
            self.set_variants(id.name.as_str(), variants, variants_limit);
            self.share_given_text(id.name.as_str(), declaration.init.as_ref());
        }
    }
    pub(in crate::embedded::walk) fn assigned_variants(
        &self,
        assignment: &AssignmentExpression<'_>,
    ) -> Option<Vec<Recovered>> {
        let name = self.assigned_name(&assignment.left)?;
        if self.append_crosses_function(&name)
            || super::helper_alias::contains(self, &assignment.right)
        {
            return None;
        }
        let right = self.recover_variants(&assignment.right)?;
        match assignment.operator {
            AssignmentOperator::Assign => Some(right),
            AssignmentOperator::Addition => {
                let binding = self.lookup(&name)?;
                if binding.variants_limit {
                    crate::embedded::forms_limit::note();
                }
                combine(binding.variants?, right)
            }
            _ => None,
        }
    }
    /// The alternatives of `name` after an imported builder helper appends `hole`.
    pub(in crate::embedded::walk) fn appended_hole_variants(
        &self,
        name: &str,
        hole: &RecoveredSql,
        site: u32,
    ) -> Option<Vec<Recovered>> {
        if self.append_crosses_function(name) {
            return None;
        }
        let binding = self.lookup(name)?;
        if binding.variants_limit {
            crate::embedded::forms_limit::note();
        }
        let prefix = binding.variants?;
        if !prefix.iter().all(|value| value.fragment) {
            return None;
        }
        let mut suffix = vec![Recovered {
            value: ValueKind::Sql,
            sql: hole.sql.clone(),
            line: hole.line,
            origins: hole.origins.clone(),
            invocations: Default::default(),
            positions: hole.positions.clone(),
            fragment: false,
            enumerated: false,
            closed_domain: false,
            type_annotation: false,
            choices: Vec::new(),
            append_sites: Vec::new(),
            first_append_offset: None,
            append_decisions: Vec::new(),
            decision_offs: Vec::new(),
            lookup: Default::default(),
            variants_truncated: false,
        }];
        self.mark_append(&mut suffix, site);
        combine(prefix, suffix)
    }

    pub(in crate::embedded::walk) fn appended_variants(
        &self,
        call: &CallExpression<'_>,
    ) -> Option<(String, Option<Vec<Recovered>>)> {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        if member.property.name != "append" {
            return None;
        }
        let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) else {
            return None;
        };
        let variants = self
            .lookup(id.name.as_str())
            .map(|binding| {
                if binding.variants_limit {
                    crate::embedded::forms_limit::note();
                }
                binding.variants
            })
            .and_then(|prefix| self.append_step(id.name.as_str(), prefix?, call));
        Some((id.name.to_string(), variants))
    }

    /// `prefix` after one `.append(..)` link on the builder `name`.
    pub(in crate::embedded::walk) fn append_step(
        &self,
        name: &str,
        mut prefix: Vec<Recovered>,
        call: &CallExpression<'_>,
    ) -> Option<Vec<Recovered>> {
        if self.append_crosses_function(name) {
            return None;
        }
        self.prepare_append(&mut prefix)?;
        let argument = super::super::super::first_call_argument(call)?;
        // A singleton already has the statement walk's exact source map.
        // Keep the imported marker here only to preserve alternative prefixes.
        let mut suffix = self.recover_append_variants(argument).or_else(|| {
            (prefix.len() > 1).then(|| super::template::append::imported_text(self, argument))?
        })?;
        self.mark_append_call(&mut suffix, call);
        combine(prefix, suffix)
    }

    pub(super) fn mark_append_call(&self, suffix: &mut [Recovered], call: &CallExpression<'_>) {
        // Fluent links share a receiver start, but their closing offsets
        // distinguish each expansion of a reused declaration.
        for value in suffix.iter_mut() {
            value.invocations.record(value.sql.len(), call.span.end);
        }
        self.mark_append(suffix, call.span.start);
    }
}

/// Reading a binding directly or through a returning helper must select
/// the same arms on the current control-flow path.
pub(super) fn on_path(mut values: Vec<Recovered>, constraints: &[(u64, u32)]) -> Vec<Recovered> {
    values.retain(|value| {
        !value.choices.iter().any(|(id, arm)| {
            constraints
                .iter()
                .any(|(other, choice)| id == other && arm != choice)
        })
    });
    values
}
