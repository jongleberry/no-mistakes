use super::super::super::Collector;
use super::super::changes::call_arg_position;
use super::super::member_path::{is_transparent_wrapper, MemberPath};
use super::key::MAX_CONDITION_DEPTH;
use super::relation::{ConditionKey, MemberRoot};
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, IdentifierReference};
use oxc_ast::AstKind;
use oxc_span::GetSpan;
use oxc_syntax::operator::UnaryOperator;
use rustc_hash::FxHashMap;

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn comparable_member(
        &self,
        expr: &'ast Expression<'ast>,
        depth: usize,
    ) -> Option<ConditionKey> {
        self.resolve_member_root(expr, Vec::new(), depth)
    }

    pub(super) fn destructured_member(
        &self,
        ident: &IdentifierReference<'ast>,
    ) -> Option<(&'ast Expression<'ast>, String)> {
        let scope = self.bindings.semantic.scoping();
        let symbol = self.bindings.symbol(ident)?;
        if !scope.symbol_flags(symbol).is_const_variable() || !self.is_immutable_symbol(symbol) {
            return None;
        }
        let decl = self
            .bindings
            .semantic
            .nodes()
            .kind(scope.symbol_declaration(symbol))
            .as_variable_declarator()?;
        if decl.span.end > ident.span.start {
            return None;
        }
        let BindingPattern::ObjectPattern(pattern) = &decl.id else {
            return None;
        };
        let init = decl.init.as_ref()?;
        let prop = self.read_constants.lookup_destructured_member(
            std::ptr::from_ref(decl).addr(),
            symbol,
            || {
                let mut map = FxHashMap::default();
                for prop in &pattern.properties {
                    self.read_constants.record_destructured_prop_visit();
                    if let BindingPattern::BindingIdentifier(bound) = &prop.value {
                        if let (Some(sym), Some(key)) =
                            (bound.symbol_id.get(), property_key_name(&prop.key))
                        {
                            map.insert(sym, key.into_owned());
                        }
                    }
                }
                map
            },
        )?;
        Some((init, prop))
    }

    pub(super) fn resolve_member_root(
        &self,
        expr: &'ast Expression<'ast>,
        mut props: Vec<String>,
        depth: usize,
    ) -> Option<ConditionKey> {
        if depth > MAX_CONDITION_DEPTH {
            return None;
        }
        let mut current = unwrap_ts_wrappers(expr);
        while let Some(member) = current.as_member_expression() {
            let prop = member.static_property_name()?.as_str()?;
            props.push(prop.to_owned());
            current = unwrap_ts_wrappers(member.object());
        }
        match current {
            Expression::ImportMeta(_) => (!props.is_empty()).then(|| {
                props.reverse();
                ConditionKey::Member(MemberRoot::ImportMeta, props)
            }),
            Expression::Identifier(ident) => self.resolve_symbol_root(ident, props, depth),
            _ => None,
        }
    }

    fn has_process_write(&self) -> bool {
        *self.read_constants.process_mutated.get_or_init(|| {
            let scope = self.bindings.semantic.scoping();
            let nodes = self.bindings.semantic.nodes();
            let Some(refs) = scope.root_unresolved_references().get("process") else {
                return false;
            };
            refs.iter().any(|&ref_id| {
                let node_id = scope.get_reference(ref_id).node_id();
                let mut span = nodes.kind(node_id).span();
                let mut path = MemberPath::new();
                for parent in nodes.ancestor_kinds(node_id) {
                    if is_transparent_wrapper(parent) || path.step(parent, span) {
                        span = parent.span();
                        continue;
                    }
                    if path.has_member() && path.first_property().is_some_and(|p| p != "env") {
                        return false;
                    }
                    return match parent {
                        AstKind::AssignmentExpression(set) if set.left.span() == span => true,
                        AstKind::AssignmentExpression(assign)
                            if path.depth() <= 1 && assign.right.span() == span =>
                        {
                            true
                        }
                        AstKind::UpdateExpression(_) => true,
                        AstKind::UnaryExpression(u) => u.operator == UnaryOperator::Delete,
                        AstKind::CallExpression(call) if self.mutates_first_arg(call, span) => true,
                        AstKind::VariableDeclarator(decl)
                            if path.depth() <= 1
                                && decl.init.as_ref().is_some_and(|i| i.span() == span) =>
                        {
                            (path.depth() == 0
                                || !matches!(decl.id, BindingPattern::ObjectPattern(_)))
                                && decl
                                    .id
                                    .get_binding_identifiers()
                                    .into_iter()
                                    .filter_map(|id| id.symbol_id.get())
                                    .any(|sym| self.is_symbol_changed(sym))
                        }
                        AstKind::CallExpression(call) if path.depth() <= 1 => {
                            call_arg_position(&call.arguments, span).is_some()
                                && !self.is_readonly_call(call, false)
                        }
                        _ => false,
                    };
                }
                false
            })
        })
    }

    fn resolve_symbol_root(
        &self,
        ident: &IdentifierReference<'ast>,
        mut props: Vec<String>,
        depth: usize,
    ) -> Option<ConditionKey> {
        let Some(sym) = self.bindings.symbol(ident) else {
            return (ident.name == "process" && !props.is_empty() && !self.has_process_write())
                .then(|| {
                    props.reverse();
                    ConditionKey::Member(MemberRoot::Process, props)
                });
        };
        if !self.is_immutable_symbol(sym) || self.is_symbol_changed(sym) {
            return None;
        }
        if let Some(init) = self.bindings.constant_initializer(ident) {
            let inner = unwrap_ts_wrappers(init);
            if matches!(inner, Expression::Identifier(_)) || inner.as_member_expression().is_some()
            {
                return self.resolve_member_root(inner, props, depth + 1);
            }
            if let Some(resolved) = self.resolve_member_root(inner, props.clone(), depth + 1) {
                return Some(resolved);
            }
        } else if let Some((init, prop)) = self.destructured_member(ident) {
            props.push(prop);
            return self.resolve_member_root(init, props, depth + 1);
        }
        (!props.is_empty()).then(|| {
            props.reverse();
            ConditionKey::Member(MemberRoot::Symbol(sym), props)
        })
    }
}
