//! A configured argument supplies a candidate path. Only the SQL parser
//! can decide whether the enclosing expression actually names a relation.
use super::dynamic::argument;
use crate::template_relations::tags::Bindings;
use no_mistakes_ts_facts::{ast::module_export_name, syntax_helpers::unwrap_ts_wrappers};
use oxc_ast::{
    ast::{CallExpression, Expression},
    AstKind,
};
use oxc_span::GetSpan;

impl<'a> Bindings<'_, 'a> {
    pub(super) fn relation_path(&self, expr: &'a Expression<'a>) -> Option<String> {
        member_path(expr).or_else(|| self.wrapped_path(expr))
    }

    pub(super) fn identifier_chain(
        &self,
        receiver: &'a Expression<'a>,
        links: &[&'a CallExpression<'a>],
    ) -> bool {
        let Expression::Identifier(name) = unwrap_ts_wrappers(receiver) else {
            return false;
        };
        if self.identifier_helpers.is_empty()
            || !links
                .iter()
                .filter_map(|link| argument(link))
                .any(|arg| self.wrapped_path(arg).is_some())
        {
            return false;
        }
        let Some(symbol) = self.symbol(name) else {
            return false;
        };
        // References to an alias cannot tell us how the original builder was used.
        if !matches!(
            self.initializer(symbol).map(unwrap_ts_wrappers),
            Some(Expression::TaggedTemplateExpression(_))
        ) {
            return false;
        }
        let nodes = self.semantic.nodes();
        let scoping = self.semantic.scoping();
        let declaration = scoping.symbol_declaration(symbol);
        let statement = nodes.parent_id(links[0].node_id.get());
        // A previous use could already have changed the SQL prefix.
        matches!(nodes.kind(statement), AstKind::ExpressionStatement(_))
            && nodes.parent_id(statement) == nodes.parent_id(nodes.parent_id(declaration))
            && scoping
                .get_resolved_references(symbol)
                .all(|r| nodes.kind(r.node_id()).span().start >= name.span.start)
    }

    fn wrapped_path(&self, mut expr: &'a Expression<'a>) -> Option<String> {
        if self.identifier_helpers.is_empty() {
            return None;
        }
        for _ in 0..super::fragments::MAX_DEPTH {
            match unwrap_ts_wrappers(expr) {
                Expression::Identifier(id) => {
                    expr = self.initializer(self.symbol(id)?)?;
                    if expr.span().end > id.span.start {
                        return None;
                    }
                }
                Expression::CallExpression(call) if !call.optional => {
                    let index = self.helper_index(&call.callee)?;
                    let args = call.arguments.get(..=index)?;
                    if args.iter().any(|arg| arg.as_expression().is_none()) {
                        return None;
                    }
                    return member_path(args[index].as_expression()?);
                }
                _ => return None,
            }
        }
        None
    }

    fn helper_index(&self, callee: &'a Expression<'a>) -> Option<usize> {
        let Expression::Identifier(id) = unwrap_ts_wrappers(callee) else {
            return None;
        };
        let symbol = self.symbol(id)?;
        let scoping = self.semantic.scoping();
        if scoping.symbol_is_mutated(symbol) {
            return None;
        }
        let declaration = scoping.symbol_declaration(symbol);
        let module = self.module(declaration)?;
        let name = match self.semantic.nodes().kind(declaration) {
            AstKind::ImportSpecifier(s) if !s.import_kind.is_type() => {
                module_export_name(&s.imported)
            }
            AstKind::ImportDefaultSpecifier(_) => "default".into(),
            _ => return None,
        };
        self.identifier_helpers
            .iter()
            .find_map(|(key, index)| (key.module == module && key.name == name).then_some(*index))
    }
}

pub(super) fn member_path(mut expr: &Expression<'_>) -> Option<String> {
    let mut parts = Vec::new();
    loop {
        match unwrap_ts_wrappers(expr) {
            Expression::StaticMemberExpression(member) => {
                parts.push(member.property.name.as_str());
                expr = &member.object;
            }
            Expression::Identifier(root) if !parts.is_empty() => {
                parts.push(root.name.as_str());
                parts.reverse();
                return Some(parts.join("."));
            }
            _ => return None,
        }
    }
}
