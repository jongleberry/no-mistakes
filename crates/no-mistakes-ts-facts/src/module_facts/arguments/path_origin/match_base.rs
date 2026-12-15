use super::super::{ArgumentValue, ArgumentValues};
use super::{PathAnchor, PathOrigin, Projector};
use oxc_ast::{ast::Expression, AstKind};

impl<'a> Projector<'a, '_> {
    pub(super) fn glob_match_base_call(
        &mut self,
        arguments: &ArgumentValues,
        callee: &Expression<'a>,
    ) -> bool {
        match_base(arguments) && self.glob_package_callee(callee, 0)
    }

    fn glob_package_callee(&mut self, callee: &Expression<'a>, depth: usize) -> bool {
        if depth >= 16 {
            return false;
        }
        let id = match callee.get_inner_expression() {
            Expression::Identifier(id) => id,
            Expression::StaticMemberExpression(member) => {
                match member.object.get_inner_expression() {
                    Expression::Identifier(id) => id,
                    _ => return false,
                }
            }
            _ => return false,
        };
        let Some(symbol) = self.binding_symbol(id) else {
            return false;
        };
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        if let AstKind::ImportDeclaration(import) = self.semantic.nodes().parent_kind(declaration) {
            return crate::ast::js_literal(&import.source) == "glob";
        }
        if let AstKind::VariableDeclarator(binding) = self.semantic.nodes().kind(declaration) {
            if self.immutable_binding(symbol)
                && id.span.start >= binding.span.end
                && binding
                    .init
                    .as_ref()
                    .is_some_and(|init| self.glob_require(init))
            {
                return true;
            }
        }
        self.const_init(id)
            .is_some_and(|init| self.glob_package_callee(init, depth + 1))
    }

    fn glob_require(&self, expression: &Expression<'a>) -> bool {
        let mut expression = expression.get_inner_expression();
        while let Expression::StaticMemberExpression(member) = expression {
            expression = member.object.get_inner_expression();
        }
        self.global_require_source(expression)
            .is_some_and(|source| source == "glob")
    }
}

/// A separator-free `matchBase` pattern is a recursive basename search.
pub(super) fn apply_match_base(mut path: PathOrigin, enabled: bool) -> PathOrigin {
    if !enabled {
        return path;
    }
    if path.alternatives.is_empty() {
        mark_atom(&mut path);
    } else {
        for atom in &mut path.alternatives {
            mark_atom(atom);
        }
    }
    path
}

fn mark_atom(atom: &mut PathOrigin) {
    if atom.anchor == PathAnchor::Relative && atom.segments.len() <= 1 && !atom.has_path_separator {
        atom.glob_match_base = true;
    }
}

fn match_base(arguments: &ArgumentValues) -> bool {
    let Some(ArgumentValue::Object(options)) = arguments.values.get(1) else {
        return false;
    };
    !matches!(
        options.get("matchBase"),
        None | Some(ArgumentValue::Scalar(serde_json::Value::Bool(false)))
    )
}
