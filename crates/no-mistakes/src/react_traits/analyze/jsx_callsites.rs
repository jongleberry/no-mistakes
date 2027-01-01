//! Collect every JSX callsite in a file together with the props passed and the
//! `(module, exported_name)` it renders, where `module` is an unresolved import
//! specifier or, for a local component, the file's path. Used by the reverse
//! `react usages` query to find where a component is rendered. Unlike `jsx_children`, this is not
//! restricted to a single component span — it scans the whole file.

mod parameters;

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

#[derive(Default)]
struct Sites<'a> {
    elements: Vec<&'a JSXOpeningElement<'a>>,
    has_candidate: bool,
}

impl<'a> Visit<'a> for Sites<'a> {
    fn visit_formal_parameter(&mut self, param: &oxc_ast::ast::FormalParameter<'a>) {
        self.has_candidate |= param
            .pattern
            .get_binding_identifier()
            .is_some_and(|id| super::components::is_component_name(id.name.as_str()));
        walk::walk_formal_parameter(self, param);
    }

    fn visit_jsx_opening_element(&mut self, elem: &JSXOpeningElement<'a>) {
        self.elements.push(self.alloc(elem));
        walk::walk_jsx_opening_element(self, elem);
    }
}

struct Callsites<'a> {
    import_table: &'a ImportTable,
    loaders: &'a ImportTable,
    scope: Option<&'a oxc_semantic::Scoping>,
    local_components: &'a HashMap<String, String>,
    file_path: &'a PathBuf,
    source: &'a str,
    callsites: Vec<RawCallsite>,
}

impl Callsites<'_> {
    fn record(&mut self, elem: &JSXOpeningElement<'_>, parameters: &parameters::Targets) {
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
            let bound = elem
                .name
                .get_identifier()
                .and_then(|id| parameters.get(&id.span));
            if let Some(names) = bound {
                if first.is_some() {
                    return;
                }
                // Two local aliases can import the same component.
                let mut targets = std::collections::BTreeSet::new();
                for name in names {
                    targets.extend(resolve_target(
                        name,
                        None,
                        self.import_table,
                        self.local_components,
                        self.file_path,
                    ));
                    if let Some(entry) = self.loaders.get(name) {
                        targets.insert((entry.module.clone(), entry.exported_name.clone()));
                    }
                }
                for (module, export) in targets {
                    self.push(elem, module, export, None);
                }
                return;
            }
            if let Some(entry) = self.loaders.get(&root) {
                if !self
                    .scope
                    .is_some_and(|scope| parameters::module_reference(scope, &elem.name))
                {
                    return;
                }
                self.push(
                    elem,
                    entry.module.clone(),
                    entry.exported_name.clone(),
                    first.clone(),
                );
            }
            if let Some((module, export)) = resolve_target(
                &root,
                first.as_deref(),
                self.import_table,
                self.local_components,
                self.file_path,
            ) {
                let member = if namespace { properties.next() } else { first };
                self.push(elem, module, export, member);
            }
        }
    }

    fn push(
        &mut self,
        elem: &JSXOpeningElement<'_>,
        resolved_path: PathBuf,
        exported_name: String,
        member: Option<String>,
    ) {
        let line = crate::codebase::ts_source::line_number(self.source, elem.span.start);
        let mut props = Vec::new();
        let mut has_spread = false;
        for attr in &elem.attributes {
            match attr {
                JSXAttributeItem::Attribute(a) => props.push(attribute_name(&a.name)),
                JSXAttributeItem::SpreadAttribute(_) => has_spread = true,
            }
        }
        self.callsites.push(RawCallsite {
            module: resolved_path,
            exported_name,
            member,
            line,
            props,
            has_spread,
        });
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
    semantic: Option<&oxc_semantic::Semantic<'_>>,
) -> Vec<RawCallsite> {
    let mut sites = Sites::default();
    sites.visit_program(program);
    let needs_scope = !sites.elements.is_empty() && (sites.has_candidate || !loaders.is_empty());
    let built = (semantic.is_none() && needs_scope).then(|| {
        oxc_semantic::SemanticBuilder::new()
            .with_build_nodes(sites.has_candidate)
            .build(program)
    });
    let semantic = semantic.or_else(|| built.as_ref().map(|built| &built.semantic));
    let parameters = semantic
        .filter(|_| sites.has_candidate)
        .map(parameters::collect)
        .unwrap_or_default();
    let local_components = collect_local_components(program);
    let mut visitor = Callsites {
        import_table,
        loaders,
        scope: semantic.map(oxc_semantic::Semantic::scoping),
        local_components: &local_components,
        file_path,
        source,
        callsites: Vec::new(),
    };
    for elem in sites.elements {
        visitor.record(elem, &parameters);
    }
    visitor.callsites
}
