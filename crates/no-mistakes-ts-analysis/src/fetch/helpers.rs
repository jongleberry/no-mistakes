use crate::fetch::visitor::FetchVisitor;
use oxc_ast::ast::{ImportDeclarationSpecifier, ImportOrExportKind, Program, Statement};
use oxc_semantic::{Scoping, Semantic, SemanticBuilder};

#[derive(Clone, Debug)]
pub struct HttpClientHelper {
    pub module: String,
    pub export: String,
    pub method: String,
    pub url_argument: usize,
}

/// True when `program` has a value import from a configured helper module.
pub fn imports_helper_module(program: &Program<'_>, helpers: &[HttpClientHelper]) -> bool {
    program.body.iter().any(|statement| {
        matches!(statement, Statement::ImportDeclaration(import)
            if import.import_kind != ImportOrExportKind::Type
                && helpers.iter().any(|helper| import.source.value.as_str() == Some(helper.module.as_str())))
    })
}

impl FetchVisitor<'_> {
    pub fn configure_helpers(&mut self, program: &Program<'_>, helpers: &[HttpClientHelper]) {
        if !imports_helper_module(program, helpers) {
            return;
        }
        let built = SemanticBuilder::new().with_build_nodes(true).build(program);
        self.configure_helpers_with_semantic(program, helpers, &built.semantic);
    }

    pub fn configure_helpers_with_semantic(
        &mut self,
        program: &Program<'_>,
        helpers: &[HttpClientHelper],
        semantic: &Semantic<'_>,
    ) {
        self.configure_helpers_with_scoping(program, helpers, semantic.scoping());
        if !self.helpers_only {
            self.fetch_env = crate::fetch_method::FetchMethodEnv::from_built_program_with_semantic(
                program,
                self.source,
                Some(semantic),
            );
            self.fetch_env_initialized = true;
        }
    }

    pub fn configure_helpers_with_scoping(
        &mut self,
        program: &Program<'_>,
        helpers: &[HttpClientHelper],
        scoping: &Scoping,
    ) {
        self.helper_references.clear();
        self.const_url_bindings.clear();
        self.const_url_references.clear();
        for statement in &program.body {
            let Statement::ImportDeclaration(import) = statement else {
                continue;
            };
            if import.import_kind == ImportOrExportKind::Type {
                continue;
            }
            let Some(specifiers) = &import.specifiers else {
                continue;
            };
            for specifier in specifiers {
                let (export, local) = match specifier {
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(specifier) => {
                        ("default", &specifier.local)
                    }
                    ImportDeclarationSpecifier::ImportSpecifier(specifier)
                        if specifier.import_kind != ImportOrExportKind::Type =>
                    {
                        (specifier.imported.name().as_str(), &specifier.local)
                    }
                    _ => continue,
                };
                let Some(symbol) = local.symbol_id.get() else {
                    continue;
                };
                for helper in helpers.iter().filter(|helper| {
                    helper.module == import.source.value.as_str().unwrap_or("")
                        && helper.export == export
                }) {
                    for reference in scoping.get_resolved_reference_ids(symbol) {
                        self.helper_references
                            .entry(*reference)
                            .or_default()
                            .push((helper.method.clone(), helper.url_argument));
                    }
                }
            }
        }
        if !self.helper_references.is_empty() {
            self.index_url_constants(program, scoping);
        }
    }

    pub fn index_url_constants(&mut self, program: &Program<'_>, scoping: &Scoping) {
        (self.const_url_bindings, self.const_url_references) =
            crate::fetch::helper_url::collect_const_url_bindings(program, scoping);
    }

    pub fn static_url(&self, arguments: &[oxc_ast::ast::Argument<'_>]) -> Option<String> {
        let url = crate::fetch::helper_url::resolve_helper_url(arguments, 0, self).ok()?;
        (!url.is_dynamic && !url.is_unsupported).then_some(url.path)
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
