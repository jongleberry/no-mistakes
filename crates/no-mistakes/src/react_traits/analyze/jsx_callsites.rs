//! Collect every JSX callsite in a file together with the props passed and the
//! `(module, exported_name)` it renders, where `module` is an unresolved import
//! specifier or, for a local component, the file's path. Used by the reverse
//! `react usages` query to find where a component is rendered. Unlike `jsx_children`, this is not
//! restricted to a single component span — it scans the whole file.

use crate::codebase::ts_source::facts::react_analysis::usages::RawCallsite;
use crate::react_traits::analyze::import_table::ImportTable;
use crate::react_traits::analyze::jsx_resolve::{
    attribute_name, collect_local_components, element_root_and_suffix, resolve_target,
};
use oxc_ast::ast::{
    JSXAttributeItem, JSXElementName, JSXMemberExpression, JSXMemberExpressionObject,
    JSXOpeningElement, Program,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::HashMap;
use std::path::PathBuf;

struct CallsiteVisitor<'a> {
    import_table: &'a ImportTable,
    loaders: &'a ImportTable,
    scope: Option<oxc_semantic::Scoping>,
    local_components: &'a HashMap<String, String>,
    file_path: &'a PathBuf,
    source: &'a str,
    callsites: Vec<RawCallsite>,
}

impl<'a> Visit<'a> for CallsiteVisitor<'a> {
    fn visit_jsx_opening_element(&mut self, elem: &JSXOpeningElement<'a>) {
        let (root_name, _) = element_root_and_suffix(&elem.name);
        if let Some(root) = root_name {
            let mut properties = properties(&elem.name).into_iter();
            let first = properties.next();
            // `ui.Card.Header` uses the export `Card` of a namespace import
            // `ui`, so the member of that export is the property after it.
            let namespace = self
                .import_table
                .get(&root)
                .is_some_and(|entry| entry.exported_name == "*");
            let local = resolve_target(
                &root,
                first.as_deref(),
                self.import_table,
                self.local_components,
                self.file_path,
            );
            // Keep the local export and the loaded export as independent targets.
            let loader = self.loaders.get(&root);
            if loader.is_some()
                && !self
                    .scope
                    .as_ref()
                    .is_some_and(|scope| module_reference(scope, &elem.name))
            {
                walk::walk_jsx_opening_element(self, elem);
                return;
            }
            let target_export =
                loader.map(|entry| (entry.module.clone(), entry.exported_name.clone()));
            let member = if namespace { properties.next() } else { first };
            let mut targets = local.into_iter().chain(target_export);
            if let Some((module, exported_name)) = targets.next() {
                let line = crate::codebase::ts_source::line_number(self.source, elem.span.start);
                let mut props = Vec::new();
                let mut has_spread = false;
                for attr in &elem.attributes {
                    match attr {
                        JSXAttributeItem::Attribute(a) => props.push(attribute_name(&a.name)),
                        JSXAttributeItem::SpreadAttribute(_) => has_spread = true,
                    }
                }
                let site = RawCallsite {
                    module,
                    exported_name,
                    member,
                    line,
                    props,
                    has_spread,
                };
                if let Some((module, exported_name)) = targets.next() {
                    self.callsites.push(RawCallsite {
                        module,
                        exported_name,
                        ..site.clone()
                    });
                }
                self.callsites.push(site);
            }
        }
        walk::walk_jsx_opening_element(self, elem);
    }
}

/// The properties after the root: `Card`, `Header` in `<ui.Card.Header>`.
fn properties(name: &JSXElementName<'_>) -> Vec<String> {
    fn walk(member: &JSXMemberExpression<'_>, found: &mut Vec<String>) {
        if let JSXMemberExpressionObject::MemberExpression(object) = &member.object {
            walk(object, found);
        }
        found.push(member.property.name.to_string());
    }
    let mut found = Vec::new();
    if let JSXElementName::MemberExpression(member) = name {
        walk(member, &mut found);
    }
    found
}

pub(crate) fn collect_jsx_callsites(
    program: &Program<'_>,
    import_table: &ImportTable,
    loaders: &ImportTable,
    file_path: &PathBuf,
    source: &str,
) -> Vec<RawCallsite> {
    let local_components = collect_local_components(program);
    let mut visitor = CallsiteVisitor {
        import_table,
        loaders,
        scope: (!loaders.is_empty()).then(|| {
            oxc_semantic::SemanticBuilder::new()
                .build(program)
                .semantic
                .into_scoping()
        }),
        local_components: &local_components,
        file_path,
        source,
        callsites: Vec::new(),
    };
    visitor.visit_program(program);
    visitor.callsites
}

fn module_reference(scope: &oxc_semantic::Scoping, name: &JSXElementName<'_>) -> bool {
    name.get_identifier().is_some_and(|id| {
        scope
            .get_reference(id.reference_id())
            .symbol_id()
            .is_some_and(|symbol| scope.get_root_binding(id.name) == Some(symbol))
    })
}
