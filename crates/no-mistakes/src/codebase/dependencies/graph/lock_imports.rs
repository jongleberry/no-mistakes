impl PreparedGraphConfig {
    #[doc(hidden)]
    pub fn enable_lock_imports<'a>(&mut self, locks: impl Iterator<Item = &'a Path>) {
        let Some(options) = self.options.as_mut() else {
            return;
        };
        for path in locks {
            match path.file_name().and_then(|name| name.to_str()) {
                Some("uv.lock" | "poetry.lock") => options.python_lock = true,
                Some("composer.lock") => options.composer_lock = true,
                _ => {}
            }
        }
    }
}

// Keep the graph factual. Only the test planner associates a distribution
// with an import, and ordinary graph requests never need these module nodes.
fn emit_lock_imports(
    facts: &crate::codebase::lang_frontends::CollectedLangFacts,
    options: &GraphConfigOptions,
    interner: &PathInterner,
    edges: &mut Vec<Edge>,
) {
    if options.python_lock {
        for file in facts.python.files.values() {
            for name in &file.imports {
                if !name.contains('=') {
                    edges.push((
                        NodeId::file_in(interner, &file.path),
                        NodeId::module(format!("python:{name}")),
                        EdgeKind::PythonImport,
                    ));
                }
            }
        }
    }
    if options.composer_lock {
        let subjects = facts.php_subjects();
        for path in facts.php.files.keys() {
            let Some(names) = subjects.subject(path) else {
                continue;
            };
            for name in names
                .php_imports
                .iter()
                .chain(&names.php_function_imports)
                .chain(&names.php_const_imports)
            {
                edges.push((
                    NodeId::file_in(interner, path),
                    NodeId::module(format!("php:{name}")),
                    EdgeKind::PhpUse,
                ));
            }
            for name in names
                .references
                .iter()
                .chain(&names.php_function_references)
                .chain(&names.php_const_references)
            {
                edges.push((
                    NodeId::file_in(interner, path),
                    NodeId::module(format!("php:{name}")),
                    EdgeKind::PhpReference,
                ));
            }
        }
    }
}
