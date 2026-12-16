use super::super::ArgumentValue;
use super::{PathAnchor, PathOrigin, Projector};
use oxc_ast::{
    ast::{CallExpression, Expression},
    AstKind,
};
use serde_json::Value;

impl<'a> Projector<'a, '_> {
    pub(super) fn glob_match_base_call(
        &mut self,
        call: &CallExpression<'a>,
        callee: &Expression<'a>,
    ) -> bool {
        self.glob_package_callee(callee, 0) && self.match_base_option(call).enabled_or_unknown()
    }

    fn match_base_option(&mut self, call: &CallExpression<'a>) -> MatchBase {
        let options = match self.expanded_argument(call, 1) {
            Some(Some(options)) => options,
            Some(None) => return MatchBase::Disabled,
            None => return MatchBase::Unknown,
        };
        if self.statically_undefined(options, 0) {
            return MatchBase::Disabled;
        }
        let (mut properties, unknown) =
            self.project_keys(options, 0, Some("matchBase"), |_, value| value);
        let Some(value) = properties.remove("matchBase") else {
            return if unknown {
                MatchBase::Unknown
            } else {
                MatchBase::Disabled
            };
        };
        self.match_base_value(value, 0)
    }

    fn match_base_value(&mut self, expression: &Expression<'a>, depth: usize) -> MatchBase {
        if depth >= 16 || !self.take() {
            return MatchBase::Unknown;
        }
        if self.statically_undefined(expression, depth) {
            return MatchBase::Disabled;
        }
        if let Expression::Identifier(id) = expression.get_inner_expression() {
            return self.const_init(id).map_or(MatchBase::Unknown, |init| {
                self.match_base_value(init, depth + 1)
            });
        }
        match self.value(expression, depth + 1) {
            ArgumentValue::Scalar(Value::Bool(false)) | ArgumentValue::Scalar(Value::Null) => {
                MatchBase::Disabled
            }
            ArgumentValue::Scalar(Value::Number(number)) if number.as_f64() == Some(0.0) => {
                MatchBase::Disabled
            }
            ArgumentValue::Scalar(Value::String(text)) if text.is_empty() => MatchBase::Disabled,
            ArgumentValue::Scalar(_) | ArgumentValue::Array(_) | ArgumentValue::Object(_) => {
                MatchBase::Enabled
            }
            ArgumentValue::Unknown => MatchBase::Unknown,
        }
    }

    fn statically_undefined(&mut self, expression: &Expression<'a>, depth: usize) -> bool {
        if depth >= 16 || !self.take() {
            return false;
        }
        let Expression::Identifier(id) = expression.get_inner_expression() else {
            return false;
        };
        if id.name == "undefined" && self.binding_symbol(id).is_none() {
            return true;
        }
        self.const_init(id)
            .is_some_and(|init| self.statically_undefined(init, depth + 1))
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

#[derive(Clone, Copy)]
enum MatchBase {
    Disabled,
    Enabled,
    Unknown,
}

impl MatchBase {
    fn enabled_or_unknown(self) -> bool {
        !matches!(self, Self::Disabled)
    }
}
