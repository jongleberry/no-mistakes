//! Separate calls that can replace a property from direct writes, for which
//! the fragment scan already knows the selected path.
use super::{unwrap_ts_wrappers, Assigned};
use oxc_ast::ast::{BindingPattern, Expression, Function, Statement};

impl Assigned {
    pub(in crate::embedded::walk) fn call_may_write(&self, name: &str, position: u32) -> bool {
        let Some(&site) = self.sites.get(&position) else {
            return false;
        };
        let owner = self.owner(site, name);
        self.components
            .as_ref()
            .and_then(|index| index.first_escape(owner, name))
            .or_else(|| self.scopes[owner].escaped.get(name).copied())
            .is_some_and(|first| {
                first != u32::MAX
                    && (first <= position || self.scopes[owner].var != self.scopes[site].var)
            })
    }

    pub(super) fn record_function(&mut self, name: &str, function: &Function<'_>) {
        self.fragments
            .register(self.current, name, &function.params);
        let scope = &mut self.scopes[self.current];
        if !scope.names.insert(name.to_owned()) {
            scope.readers.remove(name);
        } else if let Some(tag) = reader(function) {
            scope.readers.insert(name.to_owned(), tag);
        }
    }

    pub(super) fn is_reader(&self, binding: usize, name: &str) -> bool {
        let scope = &self.scopes[binding];
        !scope.writes.contains(name)
            && scope.readers.get(name).is_some_and(|tag| {
                tag.as_ref()
                    .is_none_or(|tag| !self.scopes[self.owner(binding, tag)].names.contains(tag))
            })
    }
}

// A single projection cannot write the argument. A tag receiving only
// projections follows the same local-callee check as the escape scan.
fn reader(function: &Function<'_>) -> Option<Option<String>> {
    if function.params.items.iter().any(|p| {
        p.initializer.is_some() || !matches!(p.pattern, BindingPattern::BindingIdentifier(_))
    }) {
        return None;
    }
    let [Statement::ReturnStatement(ret)] = function.body.as_ref()?.statements.as_slice() else {
        return None;
    };
    match unwrap_ts_wrappers(ret.argument.as_ref()?) {
        Expression::TaggedTemplateExpression(template)
            if template.quasi.expressions.iter().all(projection) =>
        {
            let Expression::Identifier(tag) = &template.tag else {
                return None;
            };
            if function.params.items.iter().any(|p| matches!(&p.pattern, BindingPattern::BindingIdentifier(id) if id.name == tag.name)) {
                return None;
            }
            Some(Some(tag.name.to_string()))
        }
        value if projection(value) => Some(None),
        _ => None,
    }
}

fn projection(value: &Expression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(value), Expression::StaticMemberExpression(member)
        if matches!(unwrap_ts_wrappers(&member.object), Expression::Identifier(_)))
}
