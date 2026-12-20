use super::{ImportKind, ImportRequest};
use crate::fx::FxHashMap;
use oxc_ast::ast::{ImportDeclarationSpecifier, Program, Statement};
/// Every use of a named import that another module's literals could close.
pub(in crate::embedded) fn import_requests(
    facts: &crate::embedded::EmbeddedSqlFileFacts,
    program: &Program<'_>,
) -> Vec<ImportRequest> {
    let mut names = FxHashMap::default();
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        let specifier = no_mistakes_ts_facts::ast::js_literal(&import.source).into_owned();
        for binding in import.specifiers.iter().flatten() {
            if let ImportDeclarationSpecifier::ImportSpecifier(named) = binding {
                let imported = no_mistakes_ts_facts::ast::module_export_name(&named.imported);
                names.insert(
                    named.local.name.as_str(),
                    (specifier.clone(), imported.into_owned()),
                );
            }
        }
    }
    let mut uses = Vec::new();
    collect_requests(facts, &mut uses);
    if let Some(trusted) = &facts.pending_relative.export_trust {
        collect_requests(&trusted.facts, &mut uses);
    }
    uses.sort();
    uses.dedup();
    uses.into_iter()
        .filter_map(|(local, kind)| {
            let (specifier, imported) = names.get(local.as_str())?.clone();
            Some(ImportRequest {
                specifier,
                imported,
                local,
                kind,
            })
        })
        .collect()
}

fn collect_requests(
    facts: &crate::embedded::EmbeddedSqlFileFacts,
    uses: &mut Vec<(String, ImportKind)>,
) {
    for call in facts
        .calls
        .iter()
        .chain(facts.pending_relative.calls.iter().map(|p| &p.call))
    {
        if let Some(template) = &call.deferred_template {
            template.requests(uses);
        }
    }
}
