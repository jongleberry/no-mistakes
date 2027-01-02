use oxc_ast::ast::{
    BindingPattern, ExportAllDeclaration, ExportFromDeclaration, ImportDeclaration, Program,
    TSImportTypeQualifier, TSInterfaceDeclaration, TSLiteral, TSSignature, TSType,
    TSTypeAnnotation, TSTypeQueryExprName, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};

#[derive(Default)]
pub(super) struct Declarations {
    pub entries: Vec<(String, String, String)>,
    pub references: Vec<String>,
}

pub(super) fn parse(program: &Program, source: &str) -> Declarations {
    let mut result = Declarations::default();
    // OXC represents TypeScript reference directives as comments.
    static REFERENCE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r#"^///\s*<reference\s+path\s*=\s*["']([^"']+)["']"#).unwrap()
    });
    for comment in &program.comments {
        if let Some(c) = REFERENCE.captures(comment.span.source_text(source)) {
            result.references.push(c[1].to_owned());
        }
    }
    result.visit_program(program);
    result
}

impl<'a> Visit<'a> for Declarations {
    fn visit_export_from_declaration(&mut self, node: &ExportFromDeclaration<'a>) {
        if node.export_kind.is_type() {
            return;
        }
        if let Some(source) = node.source.value.as_str() {
            for spec in &node.specifiers {
                if !spec.export_kind.is_type() {
                    self.entries.push((
                        spec.exported.name().to_string(),
                        source.to_owned(),
                        spec.local.name().to_string(),
                    ));
                }
            }
        }
        walk::walk_export_from_declaration(self, node);
    }
    fn visit_export_all_declaration(&mut self, node: &ExportAllDeclaration<'a>) {
        self.module_reference(node.source.value.as_str());
    }
    fn visit_import_declaration(&mut self, node: &ImportDeclaration<'a>) {
        if node.specifiers.is_none() {
            self.module_reference(node.source.value.as_str());
        }
    }
    fn visit_variable_declarator(&mut self, node: &VariableDeclarator<'a>) {
        if let BindingPattern::BindingIdentifier(id) = &node.id {
            self.annotation(id.name.as_str(), node.type_annotation.as_deref());
        }
    }
    fn visit_ts_interface_declaration(&mut self, node: &TSInterfaceDeclaration<'a>) {
        if node.id.name == "GlobalComponents" {
            for sig in &node.body.body {
                if let TSSignature::TSPropertySignature(prop) = sig {
                    if let Some(name) = prop.key.static_name() {
                        self.annotation(
                            name.as_str().unwrap_or_default(),
                            prop.type_annotation.as_deref(),
                        );
                    }
                }
            }
        }
    }
}
impl Declarations {
    fn module_reference(&mut self, spec: Option<&str>) {
        if let Some(spec) = spec
            .filter(|s| s.starts_with("./") || s.starts_with("../") || Path::new(s).is_absolute())
        {
            self.references.push(spec.to_owned());
        }
    }

    fn annotation(&mut self, name: &str, annotation: Option<&TSTypeAnnotation<'_>>) {
        if let Some((source, export)) = annotation.and_then(|a| binding(&a.type_annotation, None)) {
            self.entries
                .push((name.to_owned(), source.to_owned(), export.to_owned()));
        }
    }
}

fn binding<'a>(ty: &'a TSType<'_>, index: Option<&'a str>) -> Option<(&'a str, &'a str)> {
    match ty {
        TSType::TSParenthesizedType(paren) => binding(&paren.type_annotation, index),
        TSType::TSTypeReference(wrapper) => {
            binding(wrapper.type_arguments.as_ref()?.params.first()?, index)
        }
        TSType::TSIndexedAccessType(access) => {
            let TSType::TSLiteralType(literal) = &access.index_type else {
                return None;
            };
            let TSLiteral::StringLiteral(key) = &literal.literal else {
                return None;
            };
            binding(&access.object_type, key.value.as_str())
        }
        TSType::TSTypeQuery(query) => {
            let TSTypeQueryExprName::TSImportType(import) = &query.expr_name else {
                return None;
            };
            let export = match &import.qualifier {
                Some(TSImportTypeQualifier::Identifier(id)) => id.name.as_str(),
                None => index?,
                Some(_) => return None,
            };
            Some((import.source.value.as_str()?, export))
        }
        _ => None,
    }
}

use super::{normalize_path, SourceStore, Warnings};
use std::path::{Path, PathBuf};
pub(super) fn read(
    store: &SourceStore,
    root: &Path,
    path: &Path,
    warnings: &mut Warnings,
) -> Declarations {
    let parsed = no_mistakes_config::require_in_root(root, path, "autoImportDeclarations")
        .and_then(|()| {
            let text = store
                .read_source_path(path)
                .map_err(|error| anyhow::anyhow!("{error}"))?;
            crate::ast::with_program(path, &text, parse)
        });
    parsed.unwrap_or_else(|error| {
        warnings.insert(path,format!(
            "Cannot read {} ({error}). Run nuxt prepare or your declaration generator. Results may be incomplete.",
            path.display()
        ));
        Default::default()
    })
}

pub(super) fn reference(dir: &Path, spec: &str) -> Option<PathBuf> {
    use crate::codebase::ts_resolver::{
        has_explicit_non_source_extension, is_declaration_path, ImportResolver,
    };
    use no_mistakes_ts_facts::extract::is_indexable;
    let next = normalize_path(&dir.join(spec));
    if is_declaration_path(&next) {
        return Some(next);
    }
    if let Some(decl) = ImportResolver::resolve_explicit_file(&next, is_declaration_path) {
        return Some(decl);
    }
    if !is_indexable(&next)
        && !has_explicit_non_source_extension(&next)
        && !crate::codebase::ts_source::is_component(&next)
    {
        return Some(next.with_added_extension("d.ts"));
    }
    None
}
