//! Only a selected value export can contribute an untagged literal.
use super::{Bindings, Unit, Units};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::{ast, AstKind};
use std::collections::BTreeSet;

impl<'a> Bindings<'_, 'a> {
    pub(super) fn constants(
        &self,
        export: AstKind<'a>,
        names: &BTreeSet<String>,
        source: &str,
        units: &mut Units,
    ) {
        let mut add = |decl: &'a ast::VariableDeclarator<'a>| {
            if let Some(unit) = self.constant(decl, source) {
                units.texts.push(unit);
            }
        };
        match export {
            AstKind::ExportDeclaration(export) => {
                let ast::Declaration::VariableDeclaration(vars) = &export.declaration else {
                    return;
                };
                for decl in &vars.declarations {
                    if let ast::BindingPattern::BindingIdentifier(id) = &decl.id {
                        if names.contains(id.name.as_str()) {
                            add(decl);
                        }
                    }
                }
            }
            AstKind::ExportNamedDeclaration(export) if !export.export_kind.is_type() => {
                for spec in &export.specifiers {
                    if spec.export_kind.is_type() || !names.contains(spec.exported.name().as_str())
                    {
                        continue;
                    }
                    let scope = self.semantic.scoping();
                    if let Some(symbol) = scope.get_root_binding(spec.local.name().as_str().into())
                    {
                        if let AstKind::VariableDeclarator(decl) =
                            self.semantic.nodes().kind(scope.symbol_declaration(symbol))
                        {
                            add(decl);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn constant(&self, decl: &'a ast::VariableDeclarator<'a>, source: &str) -> Option<Unit> {
        let AstKind::VariableDeclaration(vars) =
            self.semantic.nodes().parent_kind(decl.node_id.get())
        else {
            return None;
        };
        if !vars.kind.is_const() || !matches!(decl.id, ast::BindingPattern::BindingIdentifier(_)) {
            return None;
        }
        let init = unwrap_ts_wrappers(decl.init.as_ref()?);
        match init {
            ast::Expression::TemplateLiteral(template) => Some(self.template(template, source)),
            ast::Expression::StringLiteral(_) => {
                let (text, span) = self.literal(init)?;
                Some(Unit::literal(source, text, span))
            }
            _ => None,
        }
    }
}
