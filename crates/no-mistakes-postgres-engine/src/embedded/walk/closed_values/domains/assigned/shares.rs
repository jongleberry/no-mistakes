//! Sharing relationships the mutation scan collects ahead of the walk: a
//! read inside a nested function walks before sibling declarations after it,
//! so walk-order alias edges cannot answer what a later-declared copy shares.

use super::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// Every bare identifier whose object the result of `expression` shares by
/// reference: the one object behind a copied variable, a container's stored
/// property or element, or a conditional or logical operand's selection, at
/// any depth. Scalars copy by value, but an edge for one is harmless — it
/// matters only when a member write targets the name, and a member write on
/// a scalar mutates nothing.
pub(super) fn collect_shared(expression: &Expression<'_>, out: &mut Vec<String>) {
    match unwrap_ts_wrappers(expression) {
        Expression::Identifier(ident) => out.push(ident.name.to_string()),
        Expression::ObjectExpression(object) => {
            for property in &object.properties {
                match property {
                    oxc_ast::ast::ObjectPropertyKind::ObjectProperty(property) => {
                        collect_shared(&property.value, out);
                    }
                    // A spread copies what its operand holds into the result
                    // by reference exactly as a stored property does.
                    oxc_ast::ast::ObjectPropertyKind::SpreadProperty(spread) => {
                        collect_shared(&spread.argument, out);
                    }
                    oxc_ast::ast::ObjectPropertyKind::MethodProperty(_) => {}
                }
            }
        }
        Expression::ArrayExpression(array) => {
            for element in &array.elements {
                use oxc_ast::ast::ArrayExpressionElement as Element;
                match element {
                    Element::SpreadElement(spread) => collect_shared(&spread.argument, out),
                    _ => {
                        if let Some(element) = element.as_expression() {
                            collect_shared(element, out);
                        }
                    }
                }
            }
        }
        Expression::StaticMemberExpression(member) => {
            // A member-valued copy shares the object behind the member,
            // which the root's own edges connect: what a write through the
            // copy reaches is what the root holds there.
            collect_shared(&member.object, out);
        }
        Expression::ComputedMemberExpression(member) => {
            collect_shared(&member.object, out);
        }
        // Awaiting a non-thenable returns the object itself, so the awaited
        // operand shares exactly as the bare reference does.
        Expression::AwaitExpression(awaited) => collect_shared(&awaited.argument, out),
        // An optional chain over a present receiver evaluates to the member
        // exactly as the plain member does.
        Expression::ChainExpression(chain) => {
            if let Some(member) = match &chain.expression {
                oxc_ast::ast::ChainElement::StaticMemberExpression(member) => Some(&member.object),
                oxc_ast::ast::ChainElement::ComputedMemberExpression(member) => {
                    Some(&member.object)
                }
                _ => None,
            } {
                collect_shared(member, out);
            }
        }
        Expression::ConditionalExpression(conditional) => {
            collect_shared(&conditional.consequent, out);
            collect_shared(&conditional.alternate, out);
        }
        Expression::LogicalExpression(logical) => {
            collect_shared(&logical.left, out);
            collect_shared(&logical.right, out);
        }
        // A sequence evaluates to its final operand: that is the object the
        // result shares, exactly as a conditional's selection is.
        Expression::SequenceExpression(sequence) => {
            if let Some(last) = sequence.expressions.last() {
                collect_shared(last, out);
            }
        }
        // A plain assignment evaluates to its right side: `copy = options`
        // passes the object behind `options` exactly as `options` itself
        // does. A logical one evaluates to either side — `copy ||= options`
        // is the object behind `copy` when it holds one and the object
        // behind `options` when it does not — so both join.
        Expression::AssignmentExpression(assign) => {
            use oxc_ast::ast::AssignmentOperator as Operator;
            let logical = matches!(
                assign.operator,
                Operator::LogicalAnd | Operator::LogicalOr | Operator::LogicalNullish
            );
            if logical {
                super::root_names::target_root_names(&assign.left, out);
            }
            if logical || assign.operator == Operator::Assign {
                collect_shared(&assign.right, out);
            }
        }
        _ => {}
    }
}

use super::Assigned;
use oxc_ast::ast::VariableDeclarator;

impl Assigned {
    /// A declaration copy, destructuring share, or container literal records
    /// the sharing its object creates, so a capture inside a nested function
    /// answered before the sibling declarations around its call can still
    /// connect a mutation through a later-declared copy to its source.
    pub(super) fn note_declaration_shares(&mut self, declarator: &VariableDeclarator<'_>) {
        // Whatever the initializer's shape — and a for-of head has none at
        // all — a defaulted position may supply its own object: the
        // default's sources share exactly as the position's source does.
        super::defaulted::note_defaulted_shares(self, &declarator.id);
        let Some(init) = &declarator.init else { return };
        if let oxc_ast::ast::BindingPattern::BindingIdentifier(local) = &declarator.id {
            let mut shared = Vec::new();
            collect_shared(init, &mut shared);
            for source in shared {
                self.note_share(local.name.as_str(), &source);
            }
            return;
        }
        // Every name a destructuring pattern binds to an identifier-initialized
        // source shares what the source's properties hold.
        if let Expression::Identifier(source) = unwrap_ts_wrappers(init) {
            crate::embedded::walk::resolve::for_each_bound_name(&declarator.id, &mut |name| {
                self.note_share(name, source.name.as_str());
            });
            return;
        }
        // An inline array's elements share their own sources positionally
        // exactly as an inline object's properties do by key: `[copy] =
        // [options]` shares the one object behind `options`.
        match (&declarator.id, unwrap_ts_wrappers(init)) {
            (
                oxc_ast::ast::BindingPattern::ArrayPattern(pattern),
                Expression::ArrayExpression(array),
            ) => {
                super::array_shares::note_array_literal_shares(self, pattern, array);
                return;
            }
            // An inline literal's properties share their own sources: the
            // object behind `{ inner: copy } = { inner }` is the one behind
            // `inner`, exactly as the walk-order alias edge records it.
            (
                oxc_ast::ast::BindingPattern::ObjectPattern(pattern),
                Expression::ObjectExpression(object),
            ) => {
                super::pattern_shares::note_object_literal_shares(self, pattern, object);
                return;
            }
            _ => {}
        }
        // Whatever else the initializer evaluates to — a member selection,
        // a call — every name the pattern binds may hold what its shared
        // sources hold: which part each position supplies is unproven.
        let mut shared = Vec::new();
        collect_shared(init, &mut shared);
        if shared.is_empty() {
            return;
        }
        crate::embedded::walk::resolve::for_each_bound_name(&declarator.id, &mut |name| {
            for source in &shared {
                self.note_share(name, source);
            }
        });
    }
}

impl Assigned {
    /// An argument passed to a bare callee the file itself declares escapes
    /// exactly as a member-callee argument does: the callee is unproven, its
    /// body may mutate what it receives, and no sharing edge connects its
    /// parameter to the argument. An undeclared callee is an import — the
    /// helpers the analysis proves pure — so it stays out of the scan exactly
    /// as the share edges do.
    pub(super) fn resolve_escapes(&mut self) {
        for (scope, root, callee) in std::mem::take(&mut self.pending_escapes) {
            let callee_scope = self.owner(scope, &callee);
            if !self.scopes[callee_scope].names.contains(&callee) {
                continue;
            }
            let owner = self.owner(scope, &root);
            self.scopes[owner].mutated.insert(root);
        }
    }
}
