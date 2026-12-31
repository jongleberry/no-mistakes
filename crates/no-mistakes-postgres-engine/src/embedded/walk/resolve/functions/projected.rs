//! Save a fresh builder before its return makes it escape. Only a straight-line
//! helper with scalar inputs and one final record can reuse this snapshot.
use super::ScopeVisitor;
use crate::embedded::helpers::program::exec::{run, Ret};
mod query;
use crate::embedded::helpers::{sentinel, ImportedSite, SiteArg, SiteKind};
use crate::embedded::walk::{frozen_alias, imported, variants::Recovered};
use oxc_ast::ast::{BindingPattern, Expression};
use oxc_span::GetSpan;
use query::project;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn capture_projected_builder(
        &mut self,
        expr: &Expression<'_>,
    ) -> Option<()> {
        let Expression::ObjectExpression(_) = expr else {
            return None;
        };
        let (_, name) = self.current_plain_function_key()?;
        let program = self.functions.programs.get(&name)?;
        let (key, builder) = project(program, expr.span().start)?;
        let binding = self.lookup(builder)?;
        if binding.variants_limit {
            return None;
        }
        let values = binding.variants?;
        if !values.iter().all(|v| v.fragment && !v.variants_truncated) {
            return None;
        }
        self.functions.projected.insert(name, (key, values));
        Some(())
    }

    pub(in crate::embedded::walk) fn bind_projected_builder(
        &mut self,
        pattern: &BindingPattern<'_>,
        expr: &Expression<'_>,
    ) -> Option<()> {
        let BindingPattern::ObjectPattern(object) = pattern else {
            return None;
        };
        let Expression::CallExpression(call) = expr.get_inner_expression() else {
            return None;
        };
        let Expression::Identifier(id) = call.callee.get_inner_expression() else {
            return None;
        };
        let name = id.name.as_str();
        if call.optional || object.rest.is_some() || self.shadowed_locally(name) {
            return None;
        }
        let args = imported::clause_args(self, call)?;
        if self.imported_names.contains(name) {
            let [prop] = object.properties.as_slice() else {
                return None;
            };
            let BindingPattern::BindingIdentifier(target) = &prop.value else {
                return None;
            };
            if prop.key.is_computed() {
                return None;
            }
            let key = no_mistakes_ts_facts::ast::property_key_name(&prop.key)?;
            let start = call.span.start;
            let index = self.imported_sites.borrow_mut().intern(
                start,
                ImportedSite {
                    local: name.to_string(),
                    member: Some(key.to_string()),
                    kind: SiteKind::Sql,
                    args,
                    value_used: true,
                    line: no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(
                        self.source,
                        start as usize,
                    ),
                    constant: None,
                    given: Vec::new(),
                },
            );
            let mut values = frozen_alias::hole(self, sentinel::encode(index), start);
            values[0].fragment = true;
            self.set_variants(target.name.as_str(), Some(values), false);
            return Some(());
        }
        let (key, values) = self.functions.projected.get(name)?;
        let mut binding = None;
        for prop in &object.properties {
            let BindingPattern::BindingIdentifier(target) = &prop.value else {
                return None;
            };
            if prop.key.is_computed() {
                return None;
            }
            if no_mistakes_ts_facts::ast::property_key_name(&prop.key)? == key.as_str()
                && binding.replace(target.name.to_string()).is_some()
            {
                return None;
            }
        }
        let binding = binding?;
        let mut values = self
            .narrow(name, key, &args, values)
            .unwrap_or_else(|| values.clone());
        for value in &mut values {
            value.invocations.record(value.sql.len(), call.span.start);
        }
        self.set_variants(&binding, Some(values), false);
        Some(())
    }
}

impl ScopeVisitor<'_> {
    fn narrow(
        &self,
        name: &str,
        key: &str,
        args: &[SiteArg],
        saved: &[Recovered],
    ) -> Option<Vec<Recovered>> {
        let program = self.functions.programs.get(name)?.projected_query(key)?;
        let mut callees = super::programs::SameFile {
            programs: &self.functions.programs,
            silent: &self.functions.silent,
            depth: 0,
        };
        let outcomes = run(&program, args, None, &mut callees, true)?;
        // Keep the walk's provenance and decisions. Only filter when every
        // outcome maps back to a saved form, including any unresolved holes.
        let mut texts = Vec::new();
        for outcome in outcomes {
            let Ret::Sql(text) = outcome.ret else {
                return None;
            };
            if !saved.iter().any(|v| v.sql == text.sql) {
                return None;
            }
            texts.push(text.sql);
        }
        (!texts.is_empty()).then(|| {
            saved
                .iter()
                .filter(|v| texts.contains(&v.sql))
                .cloned()
                .collect()
        })
    }
}
