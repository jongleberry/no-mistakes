/// The specifiers of the file's runtime imports and re-exports, in source order.
pub fn module_specifiers(program: &oxc_ast::ast::Program<'_>) -> Vec<String> {
    let mut specifiers = Vec::new();
    for stmt in &program.body {
        let source = match stmt {
            Statement::ImportDeclaration(import) if is_runtime_import(import) => &import.source,
            Statement::ExportFromDeclaration(export) if is_runtime_export(export) => &export.source,
            Statement::ExportAllDeclaration(export)
                if export.export_kind != ImportOrExportKind::Type =>
            {
                &export.source
            }
            _ => continue,
        };
        specifiers.push(no_mistakes_ts_facts::ast::js_literal(source).into_owned());
    }
    specifiers
}

pub fn collect_imports_from_program(
    abs_path: &Path,
    program: &oxc_ast::ast::Program<'_>,
    import_cache: &mut HashMap<PathBuf, Vec<PathBuf>>,
) -> Vec<PathBuf> {
    if let Some(cached_imports) = import_cache.get(abs_path) {
        return cached_imports.clone();
    }
    let imports: Vec<PathBuf> = module_specifiers(program)
        .iter()
        .filter_map(|specifier| resolve_import(abs_path, specifier))
        .collect();
    import_cache.insert(abs_path.to_path_buf(), imports.clone());
    imports
}
