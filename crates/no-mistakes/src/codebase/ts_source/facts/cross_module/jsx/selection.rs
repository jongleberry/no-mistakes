use super::{
    AstKind, Attribute, BindingPattern, Collector, FormalParameters, GetSpan, Parameter, Shape,
    Site, SymbolId,
};
use oxc_ast::ast::ObjectPattern;
use oxc_syntax::operator::UnaryOperator;

impl Collector<'_, '_> {
    // Account for all ways the implementation can access its first argument.
    // Flow handles direct forwarding separately, including downstream components.
    pub(super) fn selected_keys(
        &self,
        params: &FormalParameters<'_>,
        parameter: Option<&Parameter>,
        sites: &[Site],
    ) -> Option<Vec<String>> {
        if self.indirect_access() {
            return None;
        }
        let Some(first) = params.items.first() else {
            return params.rest.is_none().then(Vec::new);
        };
        let mut keys = Vec::new();
        let symbol = match &first.pattern {
            BindingPattern::ObjectPattern(pattern) => {
                select(pattern, &mut keys)?;
                let Some(rest) = &pattern.rest else {
                    return Some(keys);
                };
                rest.argument.get_binding_identifier()?.symbol_id.get()?
            }
            BindingPattern::BindingIdentifier(id) => id.symbol_id.get()?,
            _ => return None,
        };
        let spreads = self.reads(symbol, &mut keys)?;
        if spreads > 0 {
            // Each recorded spread corresponds to a distinct reference. An
            // extra use in setup or an attribute value leaves the path open.
            let binding = parameter?.binding;
            let tracked = sites
                .iter()
                .flat_map(|site| &site.attrs)
                .filter(|attr| matches!(attr, Attribute::Spread { shape: Shape::Binding(id), .. } if *id == binding))
                .count();
            if tracked != spreads {
                return None;
            }
        }
        Some(keys)
    }

    fn reads(&self, symbol: SymbolId, keys: &mut Vec<String>) -> Option<usize> {
        let scopes = self.semantic.scoping();
        if !scopes.symbol_redeclarations(symbol).is_empty() {
            return None;
        }
        let nodes = self.semantic.nodes();
        let mut spreads = 0;
        for reference in scopes.get_resolved_references(symbol) {
            let parent = nodes.parent_id(reference.node_id());
            match nodes.kind(parent) {
                AstKind::JSXSpreadAttribute(_) => spreads += 1,
                AstKind::VariableDeclarator(var) => {
                    let BindingPattern::ObjectPattern(pattern) = &var.id else {
                        return None;
                    };
                    if pattern.rest.is_some() {
                        return None;
                    }
                    select(pattern, keys)?;
                }
                AstKind::StaticMemberExpression(member) if !member.optional => {
                    // A method invocation exposes the whole receiver as `this`.
                    // A JSX spread of props.info can forward keys from inside info.
                    let read = match nodes.parent_kind(parent) {
                        AstKind::CallExpression(call) => call.callee.span() != member.span,
                        AstKind::UnaryExpression(expr) => expr.operator != UnaryOperator::Delete,
                        AstKind::ArrayExpression(_)
                        | AstKind::JSXExpressionContainer(_)
                        | AstKind::VariableDeclarator(_)
                        | AstKind::ObjectProperty(_)
                        | AstKind::StaticMemberExpression(_)
                        | AstKind::IfStatement(_)
                        | AstKind::ConditionalExpression(_)
                        | AstKind::BinaryExpression(_)
                        | AstKind::LogicalExpression(_) => true,
                        _ => false,
                    };
                    if !read {
                        return None;
                    }
                    keys.push(member.property.name.to_string());
                }
                _ => return None,
            }
        }
        Some(spreads)
    }
}

fn select(pattern: &ObjectPattern<'_>, keys: &mut Vec<String>) -> Option<()> {
    for property in &pattern.properties {
        if property.key.is_computed() {
            return None;
        }
        keys.push(property.key.static_name()?.as_str()?.to_owned());
    }
    Some(())
}
