//! What a component renders that no export names: the other components of its
//! file, and a component that one of them only stands for.
//!
//! These are followed for the traits a component inherits. They are not
//! components of the report, and `rendered`, which other consumers read, does
//! not hold them.

use crate::codebase::ts_source::facts::react_analysis::component::RenderedChild;
use crate::react_traits::analyze::components::{
    collect_local_vars, is_component_name, ComponentDef,
};
use crate::react_traits::analyze::import_table::ImportTable;
use crate::react_traits::analyze::jsx_resolve::collect_local_components;
use oxc_ast::ast::{
    BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression, Program, Statement,
    VariableDeclaration,
};
use oxc_span::{GetSpan, Span};
use std::collections::HashMap;

mod create_element;
mod stands_for;
pub(crate) use stands_for::{imported, loaded, loaded_result, returned};

pub(crate) struct SameFile<'a> {
    /// The declarations that are not reported components, in source order:
    /// those the file does not export, and exported aliases such as
    /// `export const Body = Loader`.
    pub(crate) hidden: Vec<ComponentDef>,
    imports: &'a ImportTable,
    exported: HashMap<String, String>,
    /// The child name for each `hidden` declaration, also one that `exported`
    /// has, and for the name of the function or class that is the default
    /// export.
    names: HashMap<String, String>,
    /// The initializer of each declaration, by the declaration's span.
    initializers: HashMap<Span, &'a Expression<'a>>,
}

impl<'a> SameFile<'a> {
    /// Keep declaration identity for traits and aliases, but start execution
    /// at the wrapped class, never at an arbitrary method inside a factory.
    pub(super) fn render_root(&self, declaration: Span) -> Span {
        match self
            .initializers
            .get(&declaration)
            .map(|expr| expr.get_inner_expression())
        {
            Some(Expression::CallExpression(call)) => {
                super::components::wrapped_class(call).unwrap_or(declaration)
            }
            _ => declaration,
        }
    }

    pub(crate) fn collect(
        program: &'a Program<'a>,
        imports: &'a ImportTable,
        reported: &[ComponentDef],
    ) -> Self {
        let mut declared: Vec<(&str, Span)> = collect_local_vars(program).into_iter().collect();
        let mut initializers = HashMap::new();
        let mut names = HashMap::new();
        let mut forwarded = std::collections::HashSet::new();
        for statement in &program.body {
            match statement {
                Statement::ExportFromDeclaration(export) if !export.export_kind.is_type() => {
                    for spec in &export.specifiers {
                        if !spec.export_kind.is_type() {
                            forwarded.insert(crate::ast::module_export_name(&spec.exported));
                        }
                    }
                }
                Statement::VariableDeclaration(declaration) => {
                    declarators(declaration, &mut declared, &mut initializers);
                }
                Statement::ExportDeclaration(export) => {
                    if let Declaration::VariableDeclaration(declaration) = &export.declaration {
                        declarators(declaration, &mut declared, &mut initializers);
                    }
                }
                Statement::ExportDefaultDeclaration(export) => {
                    if let Some(expression) = export.declaration.as_expression() {
                        initializers.insert(export.span, expression);
                    }
                    let id = match &export.declaration {
                        ExportDefaultDeclarationKind::FunctionDeclaration(f) => f.id.as_ref(),
                        ExportDefaultDeclarationKind::ClassDeclaration(c) => c.id.as_ref(),
                        _ => None,
                    };
                    if let Some(id) = id {
                        names.insert(id.name.to_string(), "default".to_string());
                    }
                }
                _ => {}
            }
        }
        declared.sort_by_key(|(_, span)| span.start);
        let mut hidden = Vec::new();
        for (name, span) in declared {
            if reported.iter().any(|def| def.span == span) {
                continue;
            }
            // An export can give this name to another component.
            let shown = if forwarded.contains(name) || reported.iter().any(|def| def.name == name) {
                format!("{name} (local)")
            } else {
                name.to_string()
            };
            names.insert(name.to_string(), shown.clone());
            hidden.push(ComponentDef { name: shown, span });
        }
        Self {
            hidden,
            imports,
            exported: collect_local_components(program),
            names,
            initializers,
        }
    }

    /// The child for an element of a name that `rendered` cannot resolve.
    pub(crate) fn element(&self, root: &str) -> Option<RenderedChild> {
        if self.imports.contains_key(root) {
            return None;
        }
        self.names.get(root).map(|name| RenderedChild {
            name: name.clone(),
            specifier: None,
        })
    }

    /// The component that `name`, or `name.member`, refers to.
    fn resolve(&self, name: &str, member: Option<&str>) -> Option<RenderedChild> {
        if let Some(entry) = self.imports.get(name) {
            let exported = match member {
                Some(member) if entry.exported_name == "*" => member,
                Some(_) => return None,
                None => &entry.exported_name,
            };
            return Some(RenderedChild {
                name: exported.to_string(),
                specifier: entry.module.to_str().map(str::to_owned),
            });
        }
        if member.is_some() || !is_component_name(name) {
            return None;
        }
        self.names
            .get(name)
            .or_else(|| self.exported.get(name))
            .map(|name| RenderedChild {
                name: name.clone(),
                specifier: None,
            })
    }
}

fn declarators<'a>(
    declaration: &'a VariableDeclaration<'a>,
    declared: &mut Vec<(&'a str, Span)>,
    initializers: &mut HashMap<Span, &'a Expression<'a>>,
) {
    for declarator in &declaration.declarations {
        let (BindingPattern::BindingIdentifier(id), Some(init)) =
            (&declarator.id, &declarator.init)
        else {
            continue;
        };
        initializers.insert(declarator.span(), init);
        // `const Body = Loader` declares a component of its own too.
        let alias = matches!(
            init.get_inner_expression(),
            Expression::Identifier(_) | Expression::StaticMemberExpression(_)
        );
        let name = id.name.as_str();
        if alias && is_component_name(name) && !declared.iter().any(|(known, _)| *known == name) {
            declared.push((name, declarator.span));
        }
    }
}
