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
        _ => {}
    }
}

use super::Assigned;
use oxc_ast::ast::{AssignmentExpression, VariableDeclarator};

impl Assigned {
    /// A declaration copy, destructuring share, or container literal records
    /// the sharing its object creates, so a capture inside a nested function
    /// answered before the sibling declarations around its call can still
    /// connect a mutation through a later-declared copy to its source.
    pub(super) fn note_declaration_shares(&mut self, declarator: &VariableDeclarator<'_>) {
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
        // An inline literal's properties share their own sources: the object
        // behind `{ inner: copy } = { inner }` is the one behind `inner`,
        // exactly as the walk-order alias edge records it.
        let oxc_ast::ast::BindingPattern::ObjectPattern(pattern) = &declarator.id else {
            return;
        };
        let Expression::ObjectExpression(object) = unwrap_ts_wrappers(init) else {
            return;
        };
        for property in &pattern.properties {
            let (oxc_ast::ast::BindingPattern::BindingIdentifier(local), key) =
                (&property.value, &property.key)
            else {
                continue;
            };
            let Some(key) = no_mistakes_ts_facts::ast::property_key_name(key) else {
                continue;
            };
            let value = object.properties.iter().rev().find_map(|candidate| {
                let oxc_ast::ast::ObjectPropertyKind::ObjectProperty(candidate) = candidate else {
                    return None;
                };
                match no_mistakes_ts_facts::ast::property_key_name(&candidate.key) {
                    Some(name) if name == key => {}
                    _ => return None,
                }
                Some(&candidate.value)
            });
            let mut shared = Vec::new();
            if let Some(value) = value {
                collect_shared(value, &mut shared);
            }
            for source in shared {
                self.note_share(local.name.as_str(), &source);
            }
        }
    }

    /// An assignment copy shares its object exactly as a declaration copy
    /// does, so the scan records the same edge for it.
    pub(super) fn note_assignment_share(&mut self, assign: &AssignmentExpression<'_>) {
        if let Some(oxc_ast::ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(local)) =
            assign.left.as_simple_assignment_target()
        {
            let mut shared = Vec::new();
            collect_shared(&assign.right, &mut shared);
            for source in shared {
                self.note_share(local.name.as_str(), &source);
            }
            return;
        }
        // A destructuring assignment rebinds its names exactly as the
        // declaration form does: every one shares what an identifier
        // source's properties hold.
        if let Expression::Identifier(source) = unwrap_ts_wrappers(&assign.right) {
            crate::embedded::walk::resolve::functions::reassigned::for_each_assigned_name(
                &assign.left,
                &mut |name| self.note_share(name, source.name.as_str()),
            );
        }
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
