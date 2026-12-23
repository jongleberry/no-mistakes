//! What an `.append` receiver can hold, over every place its binding gets a
//! value.
use crate::embedded::matches_trusted_sql_import;
use crate::template_relations::tags::{Bindings, Trust};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::{ast, AstKind};
use oxc_semantic::{Reference, SymbolId};
use std::collections::HashSet;

/// Ordered so that the strongest candidate of a binding wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Holds {
    /// Nothing that is SQL.
    Other,
    Unknown,
    /// A trusted template, at least sometimes.
    Builder,
}

/// Global constructors whose `.append` takes no SQL.
const NOT_SQL: &[&str] = &[
    "Array",
    "DocumentFragment",
    "FormData",
    "Headers",
    "URLSearchParams",
];

/// The receiver of an `.append(...)` call, however the property is written.
pub(super) fn appended_to<'a>(
    call: &'a ast::CallExpression<'a>,
) -> Option<&'a ast::Expression<'a>> {
    match call.callee.without_parentheses() {
        ast::Expression::StaticMemberExpression(member) => {
            (member.property.name == "append").then_some(&member.object)
        }
        ast::Expression::ComputedMemberExpression(member) => {
            matches!(&member.expression, ast::Expression::StringLiteral(name) if name.value == "append")
                .then_some(&member.object)
        }
        _ => None,
    }
}

impl<'a> Bindings<'_, 'a> {
    /// Whether the file imports from a module of a configured tag. Elsewhere an
    /// `.append` on an unknown value has nothing to do with SQL.
    pub(super) fn imports_tag_module(&self) -> bool {
        let trusted = |source: &str| {
            let mut names = self.tags.iter().map(|tag| tag.name.as_str());
            names.any(|name| matches_trusted_sql_import(source, name, self.tags))
        };
        self.semantic.nodes().iter().any(|node| match node.kind() {
            AstKind::ImportDeclaration(import) => import.source.value.as_str().is_some_and(trusted),
            AstKind::TSExternalModuleReference(module) => {
                module.expression.value.as_str().is_some_and(trusted)
            }
            AstKind::CallExpression(call) => matches!(
                (&call.callee, call.arguments.first()),
                (ast::Expression::Identifier(callee), Some(ast::Argument::StringLiteral(source)))
                    if callee.name == "require" && source.value.as_str().is_some_and(trusted)
            ),
            _ => false,
        })
    }

    pub(super) fn holds(
        &self,
        expression: &'a ast::Expression<'a>,
        seen: &mut HashSet<SymbolId>,
    ) -> Holds {
        use ast::Expression as E;
        match unwrap_ts_wrappers(expression) {
            E::TaggedTemplateExpression(tagged) => match self.tag(&tagged.tag) {
                Trust::Trusted => Holds::Builder,
                Trust::Unknown => Holds::Unknown,
                Trust::Other => Holds::Other,
            },
            E::Identifier(name) => match self.symbol(name) {
                Some(symbol) => self.held_by(symbol, seen),
                None if name.name == "undefined" => Holds::Other,
                None => Holds::Unknown,
            },
            E::ConditionalExpression(choice) => self
                .holds(&choice.consequent, seen)
                .max(self.holds(&choice.alternate, seen)),
            E::LogicalExpression(logical) => self
                .holds(&logical.left, seen)
                .max(self.holds(&logical.right, seen)),
            E::AssignmentExpression(assignment) => self.holds(&assignment.right, seen),
            E::CallExpression(call) => match appended_to(call) {
                Some(object) => self.holds(object, seen),
                None => Holds::Unknown,
            },
            E::NewExpression(new) => match &new.callee {
                E::Identifier(name)
                    if self.symbol(name).is_none() && NOT_SQL.contains(&name.name.as_str()) =>
                {
                    Holds::Other
                }
                _ => Holds::Unknown,
            },
            E::StringLiteral(_)
            | E::TemplateLiteral(_)
            | E::NumericLiteral(_)
            | E::BooleanLiteral(_)
            | E::NullLiteral(_)
            | E::ArrayExpression(_)
            | E::ObjectExpression(_)
            | E::ArrowFunctionExpression(_)
            | E::FunctionExpression(_)
            | E::BinaryExpression(_) => Holds::Other,
            _ => Holds::Unknown,
        }
    }

    /// The declaration's value and every assignment, wherever it is written.
    fn held_by(&self, symbol: SymbolId, seen: &mut HashSet<SymbolId>) -> Holds {
        // A binding already being read adds nothing to itself.
        if !seen.insert(symbol) {
            return Holds::Other;
        }
        let scoping = self.semantic.scoping();
        let writes: Vec<_> = scoping
            .get_resolved_references(symbol)
            .filter(|reference| reference.is_write())
            .collect();
        let declaration = scoping.symbol_declaration(symbol);
        let declared = match self.semantic.nodes().kind(declaration) {
            AstKind::Function(_) | AstKind::Class(_) => Some(Holds::Other),
            AstKind::VariableDeclarator(declarator)
                if matches!(declarator.id, ast::BindingPattern::BindingIdentifier(_)) =>
            {
                match &declarator.init {
                    Some(init) => Some(self.holds(init, seen)),
                    None if writes.is_empty() => Some(Holds::Unknown),
                    None => None,
                }
            }
            _ => Some(Holds::Unknown),
        };
        let written = writes.iter().map(|write| self.written(write, seen)).max();
        declared.max(written).unwrap_or(Holds::Unknown)
    }

    fn written(&self, write: &Reference, seen: &mut HashSet<SymbolId>) -> Holds {
        match self.semantic.nodes().parent_kind(write.node_id()) {
            AstKind::AssignmentExpression(assignment) => {
                let operator = assignment.operator;
                if operator.is_assign() || operator.is_logical() {
                    self.holds(&assignment.right, seen)
                } else {
                    Holds::Other
                }
            }
            _ => Holds::Unknown,
        }
    }
}
