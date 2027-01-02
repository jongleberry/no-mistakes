use super::Catalog;
use crate::codebase::ts_symbols::{Export, ExportKind, NamedImport};
use crate::codebase::{
    relative_path::relative_path_between,
    ts_source::facts::{TsFactPlan, TsFileFacts},
};
use no_mistakes_ts_facts::{
    extract::{ExtractedImport, ImportKind, ImportedBinding, ImportedBindingKind},
    module_facts::ModuleRead,
};
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use std::sync::Arc;
use std::{collections::BTreeMap, path::Path};

impl Catalog {
    pub(crate) fn enabled_for(&self, path: &Path, plan: TsFactPlan) -> bool {
        (plan.needs_import_facts() || plan.module_reads)
            && !crate::codebase::ts_resolver::is_declaration_path(path)
            && self.project(path).is_some()
    }
    pub(crate) fn apply(
        &self,
        path: &Path,
        source: &str,
        semantic: &Semantic<'_>,
        tags: &[(String, u32)],
        facts: &mut TsFileFacts,
    ) {
        let Some(project) = self.project(path) else {
            return;
        };
        component_export(path, facts);
        let scope = semantic.scoping();
        let mut uses = BTreeMap::new();
        for (name, ids) in scope.root_unresolved_references() {
            if !project.names.contains_key(name.as_str()) {
                continue;
            }
            let offset = ids
                .iter()
                .map(|id| scope.get_reference(*id))
                .filter(|r| r.is_value() && r.is_read())
                .map(|r| semantic.nodes().get_node(r.node_id()).span().start)
                .min();
            if let Some(start) = offset {
                uses.insert(name.to_string(), start);
            }
        }
        let registered = (!tags.is_empty()).then(|| {
            let raw = super::registrations::local_components(semantic);
            let mut normalized = std::collections::BTreeSet::new();
            for key in raw {
                normalized.insert(pascal_case(&key));
                normalized.insert(key);
            }
            normalized
        });
        for (tag, start) in tags {
            let name = pascal_case(tag);
            let camel = camel_case(&name);
            let bound = scope.get_root_binding(tag.as_str().into()).is_some()
                || scope.get_root_binding(name.as_str().into()).is_some()
                || scope.get_root_binding(camel.as_str().into()).is_some();
            if !bound
                && !registered
                    .as_ref()
                    .is_some_and(|keys| keys.contains(tag) || keys.contains(&name))
            {
                let key = if !project.names.contains_key(&name)
                    && project.names.contains_key(tag.as_str())
                {
                    tag.clone()
                } else {
                    name
                };
                uses.entry(key).or_insert(*start);
            }
        }
        for (local, start) in uses {
            let Some((target, export)) = project.names.get(&local) else {
                continue;
            };
            if path == target {
                continue;
            }
            let line =
                no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(source, start as usize);
            add_import(path, target, export, local, line, facts);
        }
    }
}

fn pascal_case(name: &str) -> String {
    name.split('-')
        .map(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .map(|c| format!("{}{}", c.to_ascii_uppercase(), chars.as_str()))
                .unwrap_or_default()
        })
        .collect()
}

fn camel_case(pascal: &str) -> String {
    let mut chars = pascal.chars();
    chars
        .next()
        .map(|c| format!("{}{}", c.to_ascii_lowercase(), chars.as_str()))
        .unwrap_or_default()
}

fn component_export(path: &Path, facts: &mut TsFileFacts) {
    if path.extension().is_some_and(|e| e == "vue") {
        // Vue compiles even a template-only component to a default export.
        if let Some(symbols) = facts.symbols.as_mut().map(Arc::make_mut) {
            if !symbols.exports.iter().any(|e| e.name == "default") {
                symbols.exports.push(Export {
                    name: "default".into(),
                    local: None,
                    kind: ExportKind::Default,
                    line: 1,
                    is_type_only: false,
                    is_require: false,
                });
            }
        }
    }
}

fn add_import(
    path: &Path,
    target: &Path,
    export: &str,
    local: String,
    line: u32,
    facts: &mut TsFileFacts,
) {
    let rel = relative_path_between(path.parent().unwrap_or(path), target);
    let specifier = if rel.starts_with("../") {
        rel
    } else {
        format!("./{rel}")
    };
    facts.imports.push(ExtractedImport {
        specifier: specifier.clone(),
        kind: ImportKind::Static,
        line,
        function_scope: None,
        function_scope_id: None,
        side_effect_only: false,
        re_export: false,
        runtime_reachable: false,
        mixed_type_and_value: false,
        computed: false,
    });
    let kind = if export == "default" {
        ImportedBindingKind::Default
    } else {
        ImportedBindingKind::Named
    };
    if let Some(symbols) = facts.symbols.as_mut().map(Arc::make_mut) {
        symbols.imports.push(NamedImport {
            source: specifier.clone(),
            imported: export.to_owned(),
            local: local.clone(),
            line,
            is_type_only: false,
            is_require: false,
        });
    }
    facts.imported_bindings.push(ImportedBinding {
        specifier: specifier.clone(),
        local,
        imported: export.to_owned(),
        kind,
        is_type_only: false,
    });
    facts.module_reads.push(ModuleRead {
        specifier,
        kind: ImportKind::Static,
        names: Some(vec![export.to_owned()]),
        signature_names: None,
        namespace: None,
        mocked: false,
        unused_namespace: false,
    });
}
