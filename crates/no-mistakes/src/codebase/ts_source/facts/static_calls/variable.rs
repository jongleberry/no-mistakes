//! What a variable is bound to, through its pattern and later assignments.

use super::bindings::Bindings;
use super::origin::Origin;
use oxc_ast::ast::{BindingPattern, Expression, VariableDeclarator};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, SymbolId};
use oxc_syntax::operator::AssignmentOperator;

impl<'a> Bindings<'_, 'a> {
    /// A variable holds its initializer and everything written to it later.
    pub(super) fn variable(
        &mut self,
        symbol: SymbolId,
        declarator: &'a VariableDeclarator<'a>,
    ) -> Origin {
        let initial = declarator
            .init
            .as_ref()
            .map(|init| self.pattern(&declarator.id, symbol, init));
        let semantic = self.semantic;
        let mut written: Vec<_> = semantic
            .symbol_references(symbol)
            .filter(|reference| reference.is_write())
            .flat_map(|reference| self.written(reference.node_id()))
            .collect();
        written.extend(self.redeclared(symbol, declarator));
        if written.is_empty() {
            return initial.unwrap_or(Origin::Other);
        }
        written.extend(initial);
        Origin::either(written)
    }

    /// What `var` declarations of the same name give it.
    fn redeclared(&mut self, symbol: SymbolId, first: &'a VariableDeclarator<'a>) -> Vec<Origin> {
        let semantic = self.semantic;
        semantic
            .scoping()
            .symbol_redeclarations(symbol)
            .iter()
            .filter_map(|again| match semantic.nodes().kind(again.declaration) {
                AstKind::VariableDeclarator(other) if other.span != first.span => {
                    let init = other.init.as_ref()?;
                    Some(self.pattern(&other.id, symbol, init))
                }
                _ => None,
            })
            .collect()
    }

    /// What the write at `target` can leave in the variable. Only a plain
    /// assignment proves it; any other write also leaves it unknown.
    fn written(&mut self, target: NodeId) -> Vec<Origin> {
        let semantic = self.semantic;
        let nodes = semantic.nodes();
        // The destructured names between the variable and the assigned value.
        let mut path = Vec::new();
        let mut current = target;
        loop {
            let parent = nodes.parent_node(current);
            match parent.kind() {
                AstKind::AssignmentExpression(assignment) => {
                    let plain = assignment.operator == AssignmentOperator::Assign;
                    if !plain && !assignment.operator.is_logical() {
                        return vec![Origin::Other];
                    }
                    let mut origin = self.expression(&assignment.right);
                    for name in path.iter().rev() {
                        origin = origin.member(Option::as_deref(name));
                    }
                    return if plain && current == target {
                        vec![origin]
                    } else {
                        vec![origin, Origin::Other]
                    };
                }
                AstKind::AssignmentTargetPropertyIdentifier(property) => {
                    path.push(Some(property.binding.name.to_string()));
                }
                AstKind::AssignmentTargetPropertyProperty(property) => {
                    path.push(
                        property
                            .name
                            .static_name()
                            .map(|name| name.as_js_str().display().to_string()),
                    );
                }
                AstKind::ObjectAssignmentTarget(_)
                | AstKind::AssignmentTargetWithDefault(_)
                | AstKind::AssignmentTargetRest(_)
                | AstKind::ParenthesizedExpression(_)
                | AstKind::TSAsExpression(_)
                | AstKind::TSSatisfiesExpression(_)
                | AstKind::TSNonNullExpression(_)
                | AstKind::TSTypeAssertion(_) => {}
                // `++`, loops and array patterns name no module.
                _ => return vec![Origin::Other],
            }
            current = parent.id();
        }
    }

    /// What `symbol` takes from `init` through the declarator's pattern.
    fn pattern(
        &mut self,
        pattern: &BindingPattern<'a>,
        symbol: SymbolId,
        init: &'a Expression<'a>,
    ) -> Origin {
        let path = match pattern {
            BindingPattern::BindingIdentifier(_) => Some(Vec::new()),
            pattern => path_to(pattern, symbol),
        };
        let Some(path) = path else {
            return Origin::Other;
        };
        path.iter().fold(self.expression(init), |origin, name| {
            origin.member(name.as_deref())
        })
    }
}

/// The property names leading from the destructured value to `symbol`, outermost
/// first. `None` under an array pattern, whose elements name no module.
fn path_to(pattern: &BindingPattern<'_>, symbol: SymbolId) -> Option<Vec<Option<String>>> {
    match pattern {
        BindingPattern::BindingIdentifier(id) => {
            (id.symbol_id.get() == Some(symbol)).then(Vec::new)
        }
        BindingPattern::AssignmentPattern(assignment) => path_to(&assignment.left, symbol),
        BindingPattern::ObjectPattern(object) => {
            // `const { other, ...rest } = value` copies the value.
            let rest = object.rest.as_ref();
            if rest.is_some_and(|rest| path_to(&rest.argument, symbol).is_some()) {
                return Some(Vec::new());
            }
            object.properties.iter().find_map(|property| {
                let mut path = path_to(&property.value, symbol)?;
                let name = property.key.static_name();
                path.insert(0, name.map(|name| name.as_js_str().display().to_string()));
                Some(path)
            })
        }
        BindingPattern::ArrayPattern(_) => None,
    }
}
