use super::super::selection::closed_property;
use crate::extract_helpers::static_string;
use no_mistakes_ts_analysis::ts_queues::object_bindings::ObjectBindings;
use no_mistakes_ts_facts::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers as unwrap;
use oxc_ast::ast::Expression;

#[derive(Default)]
pub(super) struct Origins {
    pub objects: FxHashSet<u32>,
    pub locals: FxHashSet<u32>,
    pub imports: FxHashSet<String>,
    pub unknown: bool,
    pub follow_destructured_token: bool,
    pub parameter_scope: Option<u32>,
}

impl Origins {
    pub(super) fn local<'a>(
        &mut self,
        name: &str,
        at: u32,
        bindings: &ObjectBindings<'a>,
        depth: usize,
    ) -> Option<&'a Expression<'a>> {
        if let Some(binding) = bindings.lookup(name, at) {
            self.locals.insert(binding.resolve_at);
            if self.follow_destructured_token {
                if let Some((_, source)) = binding.destructuring {
                    return self.follow(source, bindings, depth + 1);
                }
            }
            let Some(init) = binding.init else {
                self.parameter_scope = Some(binding.scope_start);
                self.unknown = true;
                return None;
            };
            return self.follow(init, bindings, depth + 1);
        }
        self.imports.insert(name.to_string());
        None
    }

    pub(super) fn follow<'a>(
        &mut self,
        expr: &'a Expression<'a>,
        bindings: &ObjectBindings<'a>,
        depth: usize,
    ) -> Option<&'a Expression<'a>> {
        if depth >= 64 {
            self.unknown = true;
            return None;
        }
        let expr = unwrap(expr);
        match expr {
            Expression::Identifier(id) => {
                self.local(id.name.as_str(), id.span.start, bindings, depth)
            }
            Expression::StaticMemberExpression(member) => self.member(
                &member.object,
                Some(member.property.name.as_str()),
                bindings,
                depth,
            ),
            Expression::ComputedMemberExpression(member) => {
                let name = static_string(unwrap(&member.expression));
                self.member(&member.object, name.as_deref(), bindings, depth)
            }
            Expression::ObjectExpression(object) => {
                self.objects.insert(object.span.start);
                Some(expr)
            }
            _ => Some(expr),
        }
    }

    fn member<'a>(
        &mut self,
        container: &'a Expression<'a>,
        name: Option<&str>,
        bindings: &ObjectBindings<'a>,
        depth: usize,
    ) -> Option<&'a Expression<'a>> {
        let container = self.follow(container, bindings, depth + 1);
        let property = match (container, name) {
            (Some(Expression::ObjectExpression(object)), Some(name)) => {
                closed_property(object, name).flatten()
            }
            _ => None,
        };
        let Some(property) = property else {
            self.unknown = true;
            return None;
        };
        self.follow(property, bindings, depth + 1)
    }
}
