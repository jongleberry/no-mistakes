use super::{Expression, IdentifierReference, Mutation, SymbolId, Writes};
use oxc_ast::ast::{BindingPattern, MemberExpression};
use std::collections::BTreeSet;

/// None within a path means a computed key that might name any property.
#[derive(Clone)]
pub(super) struct Target {
    symbol: SymbolId,
    path: Vec<Option<String>>,
}

impl Target {
    fn affects_selection(&self, name_only: bool, exported: bool) -> bool {
        let Some(Some(field)) = self.path.first() else {
            return true;
        };
        if name_only {
            return matches!(field.as_str(), "name" | "defineConfig");
        }
        // A field on a profile map can itself hold an entire config.
        if !exported && self.path.len() > 1 {
            return true;
        }
        !matches!(
            field.as_str(),
            "reporter" | "retries" | "workers" | "metadata" | "outputDir"
        )
    }
}

impl Writes<'_, '_> {
    pub(super) fn invalidate(&mut self, exported: Option<oxc_span::Span>, profiles: bool) {
        let mut seen = BTreeSet::new();
        while let Some((target, cause)) = self.pending.pop() {
            // Discard deadline writes before deduplication. They must not
            // consume the slot of a project directory write on the same path.
            if !profiles && target.path.last().and_then(Option::as_deref) == Some("timeout") {
                continue;
            }
            // Only the first property distinguishes the selection fields at
            // each alias boundary. Bound cycles without discarding sibling paths.
            if !seen.insert((
                target.symbol,
                cause,
                target.path.first().cloned(),
                target.path.len().min(2),
            )) {
                continue;
            }
            let direct = matches!(self.semantic.symbol_declaration(target.symbol).kind(),
                oxc_ast::AstKind::VariableDeclarator(decl) if matches!(decl.init.as_ref().map(Expression::get_inner_expression),
                    Some(Expression::ObjectExpression(object)) if Some(object.span) == exported));
            if profiles || target.affects_selection(self.name_only, direct) {
                self.invalid
                    .entry(target.symbol)
                    .and_modify(|prior| *prior = (*prior).min(cause))
                    .or_insert(cause);
            }
            if let Some(aliases) = self.aliases.get(&target.symbol) {
                for alias in aliases {
                    let mut next = alias.clone();
                    next.path.extend_from_slice(&target.path);
                    self.pending.push((next, cause));
                }
            }
        }
    }

    pub(super) fn symbol(&self, id: &IdentifierReference<'_>) -> Option<SymbolId> {
        self.semantic
            .scoping()
            .get_reference(id.reference_id.get()?)
            .symbol_id()
    }

    pub(super) fn root(&self, expression: &Expression<'_>) -> Option<Target> {
        let mut value = expression.get_inner_expression();
        let mut path = Vec::new();
        while let Some(member) = value.get_member_expr() {
            path.push(
                member
                    .static_property_name()
                    .and_then(|key| key.as_str())
                    .map(str::to_owned),
            );
            value = member.object().get_inner_expression();
        }
        // A read can return a live project. Keep the receiver as the alias
        // source, including for shallow copies whose elements are shared.
        if let Expression::CallExpression(call) = value {
            let member = call.callee.get_member_expr()?;
            let method = member.static_property_name()?.as_str()?;
            if !matches!(
                method,
                "at" | "find"
                    | "slice"
                    | "filter"
                    | "concat"
                    | "flat"
                    | "toSorted"
                    | "toReversed"
                    | "toSpliced"
                    | "with"
            ) {
                return None;
            }
            if matches!(
                path.first().and_then(|key| key.as_deref()),
                Some("name" | "testDir" | "length")
            ) {
                return None;
            }
            let mut result = self.root(member.object())?;
            result.path.push(None);
            result.path.extend(path.into_iter().rev());
            return Some(result);
        }
        let Expression::Identifier(id) = value else {
            return None;
        };
        path.reverse();
        Some(Target {
            symbol: self.symbol(id)?,
            path,
        })
    }

    pub(super) fn bind_pattern(&mut self, pattern: &BindingPattern<'_>, target: Target) {
        if let BindingPattern::ObjectPattern(object) = pattern {
            for property in &object.properties {
                let mut member = target.clone();
                member
                    .path
                    .push(crate::ast::property_key_name(&property.key).map(|key| key.into_owned()));
                self.bind_pattern(&property.value, member);
            }
            if let Some(rest) = &object.rest {
                self.bind_pattern(&rest.argument, target);
            }
            return;
        }
        for binding in pattern.get_binding_identifiers() {
            if let Some(symbol) = binding.symbol_id.get() {
                self.aliases.entry(symbol).or_default().push(target.clone());
            }
        }
    }

    pub(super) fn record(&mut self, expression: &Expression<'_>) {
        if let Some(target) = self.root(expression) {
            self.pending.push((target, Mutation::Call));
        }
    }

    pub(super) fn member_write(&mut self, member: &MemberExpression<'_>) {
        if let Some(mut target) = self.root(member.object()) {
            target.path.push(
                member
                    .static_property_name()
                    .and_then(|key| key.as_str())
                    .map(str::to_owned),
            );
            self.pending.push((target, Mutation::Write));
        }
    }
}
