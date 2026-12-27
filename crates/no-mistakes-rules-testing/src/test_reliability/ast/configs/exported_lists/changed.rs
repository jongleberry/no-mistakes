use super::super::Collector;
use crate::test_reliability::{playwright_provenance::ImportRef, ExportedProjectLists};
use oxc_ast::ast::{Program, Statement};

pub(super) fn collect_changed_imports<'ast>(
    collector: &Collector<'_, 'ast>,
    program: &'ast Program<'ast>,
    result: &mut ExportedProjectLists,
) {
    let mut push = |origin: ImportRef| {
        if !result.changed_imports.contains(&origin) {
            result.changed_imports.push(origin);
        }
    };
    for (&symbol, origin) in collector.bindings.other_imports() {
        if collector.is_imported_list_changed(symbol) {
            push(origin.clone());
        }
    }
    for statement in &program.body {
        let Statement::VariableDeclaration(decl) = statement else {
            continue;
        };
        for binding in &decl.declarations {
            let (Some(ident), Some(init)) = (binding.id.get_binding_identifier(), &binding.init)
            else {
                continue;
            };
            if ident
                .symbol_id
                .get()
                .is_none_or(|s| !collector.is_imported_list_changed(s))
            {
                continue;
            }
            if let Some(origin) = collector.origin(init) {
                if !origin.namespace && origin.names.len() <= 1 {
                    let name = origin.names.first().map_or("*", String::as_str);
                    push(ImportRef::new(&origin.module, name));
                }
            }
        }
    }
}
