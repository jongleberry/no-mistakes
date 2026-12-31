//! A closed string list filtered by a variable inside a function holds one of
//! a few known subsets. Joining it through a callback that only pastes the
//! item gives one SQL alternative per subset.
use super::filters::Predicate;
use super::{unwrap_ts_wrappers, BindingPattern, Expression, ScopeVisitor};
use crate::embedded::walk::variants::Paster;
use oxc_ast::ast::{Argument, BindingIdentifier, VariableDeclarator};
use std::collections::BTreeSet;

/// Subsets and variable assignments considered before giving up.
const LIMIT: usize = 64;

pub(in crate::embedded::walk) enum Local {
    /// An optional parameter's declared strings; it may also be `undefined`.
    Optional(Vec<String>),
    /// The members each possible value of the variables keeps, and the
    /// declaration that decides between them.
    Subsets(u32, Vec<Vec<String>>),
    /// A `number` parameter, the only index that names a tuple member or nothing.
    Number,
    Array(Vec<no_mistakes_ts_facts::derived_arrays::Val>),
    OptionalString(u32),
    Imported(u32, Box<super::deferred::List>),
    /// `(item) => `..${item}..``.
    Paster(Paster),
    Mapped(u32, Box<crate::embedded::walk::variants::Mapping>),
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn local_value(&self, name: &str) -> Option<&Local> {
        self.domains()
            .locals
            .get(self.domain_scope(name)?)?
            .get(name)
    }

    pub(super) fn note_local_value(&mut self, id: &BindingIdentifier<'_>, value: Local) {
        if let Some(frame) = self.literal_objects.closed.domains.locals.last_mut() {
            frame.insert(id.name.to_string(), value);
        }
    }

    /// `true` when `const id = ..` is a paster or a filtered closed list.
    pub(super) fn bind_local_list(&mut self, d: &VariableDeclarator<'_>) -> bool {
        let (BindingPattern::BindingIdentifier(id), Some(init)) = (&d.id, &d.init) else {
            return false;
        };
        let value = match unwrap_ts_wrappers(init) {
            Expression::ArrayExpression(array)
                if self.domains().stable_locals.contains(&id.span.start) =>
            {
                use no_mistakes_ts_facts::derived_arrays::{array_values, Ctx, Vals};
                let vals = Vals::default();
                let ctx = Ctx::new(&vals, self.source).with_object_shadowed(true);
                array_values(array, &ctx)
                    .ok()
                    .filter(|_| !ctx.had_opaque())
                    .map(Local::Array)
            }
            Expression::ArrowFunctionExpression(arrow) => self.paster(arrow).map(Local::Paster),
            Expression::CallExpression(call) => {
                if let Some(&until) = self.domains().mapped_until.get(&id.span.start) {
                    self.mapping(init)
                        .map(|mapping| Local::Mapped(until, Box::new(mapping)))
                } else if self.domains().stable_locals.contains(&id.span.start) {
                    self.imported_subset(call).or_else(|| {
                        self.subsets(call)
                            .map(|subsets| Local::Subsets(d.span.start, subsets))
                    })
                } else {
                    None
                }
            }
            _ => None,
        };
        let bound = value.is_some();
        if let Some(value) = value {
            self.note_local_value(id, value);
        }
        bound
    }

    fn subsets(&self, call: &oxc_ast::ast::CallExpression<'_>) -> Option<Vec<Vec<String>>> {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        let Expression::Identifier(list) = unwrap_ts_wrappers(&member.object) else {
            return None;
        };
        let [Argument::ArrowFunctionExpression(callback)] = call.arguments.as_slice() else {
            return None;
        };
        let [param] = callback.params.items.as_slice() else {
            return None;
        };
        let BindingPattern::BindingIdentifier(item) = &param.pattern else {
            return None;
        };
        if member.property.name != "filter"
            || member.optional
            || call.optional
            || callback.r#async
            || callback.params.rest.is_some()
            || param.initializer.is_some()
        {
            return None;
        }
        let predicate = Predicate::capture(callback.get_expression()?, &item.name, 64)?;
        if predicate.reads_field() {
            return None;
        }
        // A list past the member cap keeps fewer rows than it counts.
        let rows = self
            .array_rows(&list.name)
            .filter(|rows| rows.count == rows.items.len())?;
        let members = rows
            .items
            .iter()
            .map(|row| row.get("").filter(|_| row.len() == 1).cloned())
            .collect::<Option<Vec<_>>>()?;
        let mut assignments = vec![Vec::<(String, Option<String>)>::new()];
        let variables: BTreeSet<&str> = predicate.variables().into_iter().collect();
        if variables.is_empty() {
            return None;
        }
        for variable in variables {
            let values = self.variable_values(variable, call.span.start)?;
            assignments = assignments
                .iter()
                .flat_map(|assigned| {
                    values.iter().map(move |value| {
                        let mut next = assigned.clone();
                        next.push((variable.to_owned(), value.clone()));
                        next
                    })
                })
                .collect();
            if assignments.len() > LIMIT {
                return None;
            }
        }
        let mut subsets = Vec::new();
        for assigned in assignments {
            let lookup = |name: &str| {
                assigned
                    .iter()
                    .find(|(variable, _)| variable == name)
                    .and_then(|(_, value)| value.as_deref())
            };
            let kept: Vec<String> = members
                .iter()
                .filter(|member| {
                    let item = |field: &str| field.is_empty().then_some(member.as_str());
                    predicate.matches(&item, &lookup)
                })
                .cloned()
                .collect();
            if !subsets.contains(&kept) {
                subsets.push(kept);
            }
        }
        Some(subsets)
    }

    /// Every value a variable can hold at `position`, from its declared closed
    /// type. A guarded row is defined only inside its guard's range.
    fn variable_values(&self, name: &str, position: u32) -> Option<Vec<Option<String>>> {
        if let Some(Local::Optional(values)) = self.local_value(name) {
            return Some(
                std::iter::once(None)
                    .chain(values.iter().cloned().map(Some))
                    .collect(),
            );
        }
        let scope = self.domain_scope(name)?;
        let domain = self.declared_domain(scope, name, position)?;
        (domain.rows.count == domain.rows.items.len() && domain.field.is_none()).then(|| {
            domain
                .rows
                .items
                .iter()
                .map(|row| row.get("").cloned().map(Some))
                .collect()
        })?
    }
}

mod imported;
