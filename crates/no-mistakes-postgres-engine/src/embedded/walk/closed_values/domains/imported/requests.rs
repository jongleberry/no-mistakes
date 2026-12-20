use super::{ImportKind, ImportRequest};
use crate::fx::FxHashMap;
use oxc_ast::ast::{
    ImportDeclarationSpecifier, Program, Statement, TSTypeName, TSTypeQueryExprName,
};
use oxc_ast_visit::{walk, Visit};

/// Every use of a named import that another module's literals could close.
pub(in crate::embedded) fn import_requests(program: &Program<'_>) -> Vec<ImportRequest> {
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
    if names.is_empty() {
        return Vec::new();
    }
    let mut uses = Named::default();
    uses.visit_program(program);
    uses.found.extend(
        super::super::filtered::roots(program).map(|name| (name.to_owned(), ImportKind::Filter)),
    );
    uses.found.sort();
    uses.found.dedup();
    uses.found
        .into_iter()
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

#[derive(Default)]
struct Named {
    found: Vec<(String, ImportKind)>,
}

impl<'a> Visit<'a> for Named {
    fn visit_ts_type_reference(&mut self, reference: &oxc_ast::ast::TSTypeReference<'a>) {
        if let TSTypeName::IdentifierReference(name) = &reference.type_name {
            self.found.push((name.name.to_string(), ImportKind::Type));
        }
        walk::walk_ts_type_reference(self, reference);
    }
    fn visit_ts_type_query(&mut self, query: &oxc_ast::ast::TSTypeQuery<'a>) {
        if let TSTypeQueryExprName::IdentifierReference(name) = &query.expr_name {
            self.found.push((name.name.to_string(), ImportKind::Query));
        }
        walk::walk_ts_type_query(self, query);
    }
    fn visit_statements(&mut self, stmts: &oxc_allocator::Vec<'a, Statement<'a>>) {
        for pair in stmts.windows(2) {
            if let Some(xs) = super::super::find::guarded_receiver(&pair[0], &pair[1]) {
                self.found.push((xs.to_owned(), ImportKind::Find));
            }
        }
        walk::walk_statements(self, stmts);
    }
}
