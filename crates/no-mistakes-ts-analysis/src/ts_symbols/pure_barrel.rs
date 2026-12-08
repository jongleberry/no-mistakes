/// Returns `true` when `program` is a pure re-export module:
/// - contains at least one re-export declaration,
/// - contains only import and re-export declarations (no local declarations or
///   other top-level statements),
/// - has no side-effect imports (`import "./a"` or `import {} from "./a"`), and
/// - every non-type-only imported local binding is re-exported.
pub fn is_pure_reexport_program(program: &Program<'_>) -> bool {
    let mut has_export = false;
    let mut imported_locals: HashSet<&str> = HashSet::new();
    let mut reexported_locals: HashSet<String> = HashSet::new();
    for stmt in &program.body {
        match stmt {
            Statement::ImportDeclaration(import) => {
                let Some(specifiers) = &import.specifiers else {
                    return false;
                };
                if specifiers.is_empty() {
                    return false;
                }
                if !import.import_kind.is_type() {
                    for spec in specifiers {
                        let (local, is_type) = match spec {
                            ImportDeclarationSpecifier::ImportSpecifier(s) => {
                                (s.local.name.as_str(), s.import_kind.is_type())
                            }
                            ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                                (s.local.name.as_str(), false)
                            }
                            ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                                (s.local.name.as_str(), false)
                            }
                        };
                        if !is_type {
                            imported_locals.insert(local);
                        }
                    }
                }
            }
            Statement::ExportFromDeclaration(export) => {
                if !export.specifiers.is_empty() {
                    has_export = true;
                }
            }
            Statement::ExportAllDeclaration(_) => {
                has_export = true;
            }
            Statement::ExportNamedDeclaration(export) => {
                if !export.specifiers.is_empty() {
                    has_export = true;
                    for spec in &export.specifiers {
                        reexported_locals.insert(
                            no_mistakes_ts_facts::ast::module_export_name(&spec.local).into_owned(),
                        );
                    }
                }
            }
            Statement::ExportDefaultDeclaration(export) => match &export.declaration {
                ExportDefaultDeclarationKind::Identifier(id) => {
                    has_export = true;
                    reexported_locals.insert(id.name.as_str().to_string());
                }
                _ => return false,
            },
            _ => return false,
        }
    }
    has_export
        && imported_locals
            .iter()
            .all(|local| reexported_locals.contains(*local))
}
