use super::super::super::Collector;
use super::key::MAX_CONDITION_DEPTH;
use super::relation::{is_independent_root, ConditionKey, MemberRoot};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, IdentifierReference};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, SymbolId};
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UnaryOperator};

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn is_top_level_uncomparable(
        &self,
        expression: &'ast Expression<'ast>,
        depth: usize,
    ) -> bool {
        if depth > MAX_CONDITION_DEPTH {
            return false;
        }
        let expr = unwrap_ts_wrappers(expression);
        match expr {
            Expression::UnaryExpression(unary) => {
                unary.operator == UnaryOperator::LogicalNot
                    && self.is_top_level_uncomparable(&unary.argument, depth + 1)
            }
            Expression::CallExpression(call) => self
                .boolean_call_arg(call)
                .is_some_and(|arg| self.is_top_level_uncomparable(arg, depth + 1)),
            Expression::BinaryExpression(bin)
                if matches!(
                    bin.operator,
                    BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
                ) =>
            {
                if let Some(lit) = self.literal_key(&bin.right) {
                    !self.is_valid_literal_cmp(&bin.left, &lit, depth + 1)
                        || self.is_top_level_uncomparable(&bin.left, depth + 1)
                } else if let Some(lit) = self.literal_key(&bin.left) {
                    !self.is_valid_literal_cmp(&bin.right, &lit, depth + 1)
                        || self.is_top_level_uncomparable(&bin.right, depth + 1)
                } else {
                    self.is_impossible_env_cmp(&bin.left, &bin.right, depth + 1)
                }
            }
            Expression::LogicalExpression(logical) => match logical.operator {
                LogicalOperator::And => self.const_bool(&logical.right, depth + 1) == Some(false),
                LogicalOperator::Or => self.const_bool(&logical.right, depth + 1) == Some(true),
                LogicalOperator::Coalesce => false,
            },
            Expression::Identifier(ident) => {
                let Some(symbol) = self.bindings.symbol(ident) else {
                    return matches!(ident.name.as_str(), "NaN" | "Infinity");
                };
                if let Some(init) = self.immutable_const_init(ident) {
                    self.is_top_level_uncomparable(init, depth + 1)
                } else {
                    self.is_unproven_top_binding(symbol)
                }
            }
            _ => self.is_bare_env_object(expr, depth),
        }
    }

    pub(super) fn is_bare_env_object(&self, expr: &'ast Expression<'ast>, depth: usize) -> bool {
        matches!(
            self.comparable_member(expr, depth),
            Some(ConditionKey::Member(MemberRoot::Process | MemberRoot::ImportMeta, props))
                if props.as_slice() == ["env"]
        )
    }

    fn is_impossible_env_cmp(
        &self,
        left: &'ast Expression<'ast>,
        right: &'ast Expression<'ast>,
        depth: usize,
    ) -> bool {
        let is_env = |expr| {
            self.comparable_member(expr, depth)
                .is_some_and(|key| is_independent_root(&key))
        };
        let other = match (is_env(left), is_env(right)) {
            (true, false) => right,
            (false, true) => left,
            _ => return false,
        };
        self.is_known_boolean(other, depth)
            || self.is_known_non_env_value(other, depth)
            || (self.is_literal_container_iter_binding(other)
                && !self.is_string_literal_iter_binding(other))
    }

    pub(super) fn is_env_vs_other_runtime(
        &self,
        left: &'ast Expression<'ast>,
        right: &'ast Expression<'ast>,
        depth: usize,
    ) -> bool {
        let is_env = |expr| {
            self.comparable_member(expr, depth)
                .is_some_and(|key| is_independent_root(&key))
        };
        let other = match (is_env(left), is_env(right)) {
            (true, false) => right,
            (false, true) => left,
            _ => return false,
        };
        !self.is_known_boolean(other, depth + 1)
            && (self.is_supported_runtime_condition(other, depth + 1)
                || self.is_string_literal_iter_binding(other))
    }

    fn is_unproven_top_binding(&self, symbol: SymbolId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let decl_id = self.bindings.semantic.scoping().symbol_declaration(symbol);
        match nodes.kind(decl_id) {
            AstKind::FormalParameter(_) => !self.is_external_callback_param(decl_id),
            AstKind::FormalParameterRest(_) | AstKind::BindingRestElement(_) => true,
            AstKind::TSEnumDeclaration(e) => !e.declare,
            AstKind::VariableDeclarator(decl) => match &decl.init {
                None => self.is_literal_container_iter_decl(decl_id),
                Some(init) => {
                    !self
                        .bindings
                        .semantic
                        .scoping()
                        .symbol_flags(symbol)
                        .is_const_variable()
                        && self.const_bool(init, 0).is_some()
                }
            },
            _ => false,
        }
    }

    fn is_literal_container_iter_binding(&self, expr: &'ast Expression<'ast>) -> bool {
        let Expression::Identifier(ident) = unwrap_ts_wrappers(expr) else {
            return false;
        };
        let Some(symbol) = self.bindings.symbol(ident) else {
            return false;
        };
        let decl_id = self.bindings.semantic.scoping().symbol_declaration(symbol);
        self.is_literal_container_iter_decl(decl_id)
    }

    fn is_literal_container_iter_decl(&self, decl_id: NodeId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let parent_id = nodes.parent_id(decl_id);
        let AstKind::VariableDeclaration(_) = nodes.kind(parent_id) else {
            return false;
        };
        match nodes.parent_kind(parent_id) {
            AstKind::ForOfStatement(s) => {
                matches!(unwrap_ts_wrappers(&s.right), Expression::ArrayExpression(_))
            }
            AstKind::ForInStatement(s) => {
                matches!(
                    unwrap_ts_wrappers(&s.right),
                    Expression::ObjectExpression(_)
                )
            }
            _ => false,
        }
    }

    pub(super) fn is_immutable_symbol(&self, symbol: SymbolId) -> bool {
        self.read_constants.cached_immutable(symbol, || {
            let scope = self.bindings.semantic.scoping();
            let decl = self
                .bindings
                .semantic
                .nodes()
                .kind(scope.symbol_declaration(symbol));
            !matches!(
                decl,
                AstKind::ImportSpecifier(_)
                    | AstKind::ImportDefaultSpecifier(_)
                    | AstKind::ImportNamespaceSpecifier(_)
            ) && !scope.get_resolved_references(symbol).any(|r| r.is_write())
        })
    }

    pub(super) fn immutable_const_init(
        &self,
        ident: &IdentifierReference<'ast>,
    ) -> Option<&'ast Expression<'ast>> {
        let symbol = self.bindings.symbol(ident)?;
        self.is_immutable_symbol(symbol)
            .then(|| self.bindings.constant_initializer(ident))
            .flatten()
    }
}
