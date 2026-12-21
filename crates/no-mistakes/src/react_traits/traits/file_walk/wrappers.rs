use crate::fx::{fx_set, FxHashSet};
use oxc_ast::ast::{Expression, ImportDeclarationSpecifier as Spec, Program, Statement};
use oxc_span::{GetSpan, Span};

pub(super) struct Wrappers<'a> {
    direct: FxHashSet<&'a str>,
    namespaces: FxHashSet<&'a str>,
}

fn wrapper(name: &str) -> bool {
    matches!(name, "memo" | "forwardRef")
}

impl<'a> Wrappers<'a> {
    // The resolved file table omits external packages. Retain only React value imports.
    pub(super) fn collect(program: &'a Program<'_>) -> Self {
        let mut direct = fx_set();
        let mut namespaces = fx_set();
        for stmt in &program.body {
            let Statement::ImportDeclaration(import) = stmt else {
                continue;
            };
            if import.source.value != "react" || import.import_kind.is_type() {
                continue;
            }
            for spec in import.specifiers.iter().flatten() {
                match spec {
                    Spec::ImportDefaultSpecifier(s) => {
                        namespaces.insert(s.local.name.as_str());
                    }
                    Spec::ImportNamespaceSpecifier(s) => {
                        namespaces.insert(s.local.name.as_str());
                    }
                    Spec::ImportSpecifier(s) if !s.import_kind.is_type() => {
                        let name = crate::ast::module_export_name(&s.imported);
                        if wrapper(&name) {
                            direct.insert(s.local.name.as_str());
                        } else if name == "default" {
                            namespaces.insert(s.local.name.as_str());
                        }
                    }
                    _ => {}
                }
            }
        }
        Self { direct, namespaces }
    }

    fn matches(&self, callee: &Expression<'_>) -> bool {
        match callee {
            Expression::Identifier(id) => self.direct.contains(id.name.as_str()),
            Expression::StaticMemberExpression(m) if wrapper(m.property.name.as_str()) => {
                matches!(&m.object, Expression::Identifier(id) if self.namespaces.contains(id.name.as_str()))
            }
            _ => false,
        }
    }

    pub(super) fn render_span(&self, expr: &Expression<'_>) -> Option<Span> {
        let mut inner = expr.get_inner_expression();
        while let Expression::CallExpression(call) = inner {
            if !self.matches(&call.callee) {
                return None;
            }
            inner = call
                .arguments
                .first()?
                .as_expression()?
                .get_inner_expression();
        }
        Some(inner.span())
    }
}
