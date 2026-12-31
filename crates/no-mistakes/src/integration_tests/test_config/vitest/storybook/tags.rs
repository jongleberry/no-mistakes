use super::{read_request_source, shared, with_program, ImportResolution, Path};
use crate::integration_tests::project_config::build_globset;
use oxc_ast::ast::{Declaration, Expression, Statement};
use shared::PropertyLookup;

// The file plan cannot represent per-export filtering. Keep possible tests and
// disclose skip tags instead of removing a whole file for one skipped export.
pub(super) fn discover(
    root: &Path,
    patterns: Vec<String>,
    discovery: Option<&Path>,
    preview: Option<&Path>,
    resolver: &dyn ImportResolution,
) -> (Vec<String>, bool) {
    let (Ok(filter), Some(files)) = (build_globset(&patterns), resolver.visible_files()) else {
        return (patterns, true);
    };
    let mut found = preview.is_some_and(|path| has_filter(path, false));
    let mut stories = Vec::new();
    files.visit_visible(&mut |path| {
        if (found && discovery.is_none())
            || discovery.is_some_and(|dir| !path.starts_with(dir))
            || path.extension().is_none_or(|ext| ext == "mdx")
            || !path
                .strip_prefix(root)
                .is_ok_and(|rel| filter.is_match(rel))
        {
            return;
        }
        // Storybook's globs start at main.ts. Intersect them with test.dir
        // before Vitest prefixes the relative matches with that directory.
        if let Some(dir) = discovery {
            let rel = super::super::relative_slash_path(dir, path);
            stories.push(super::super::patterns::escape_literal(&rel));
        }
        found = found || has_filter(path, true);
    });
    if discovery.is_some() {
        stories.sort();
        (stories, found)
    } else {
        (patterns, found)
    }
}

fn has_filter(path: &Path, story: bool) -> bool {
    let Ok(source) = read_request_source(path) else {
        return true;
    };
    if !source.contains("tags") {
        return false;
    }
    with_program(path, &source, |program, source| {
        let bindings = shared::top_level_object_bindings(program);
        let filtered = |object| match shared::property_lookup_deep(
            object,
            "tags",
            &bindings,
            &Default::default(),
        ) {
            PropertyLookup::Missing => false,
            PropertyLookup::Value(tags) => {
                uncertain(shared::expression_value(tags, &bindings), source)
            }
            // A spread or computed key from another module can hold the filter.
            _ => true,
        };
        match shared::default_export_object(program, &bindings) {
            Some(object) if filtered(object) => return true,
            // An imported default object hides its tags.
            None if program
                .body
                .iter()
                .any(|stmt| matches!(stmt, Statement::ExportDefaultDeclaration(_))) =>
            {
                return true
            }
            _ => {}
        }
        // Preview's other exports are configuration helpers, not stories.
        let exported = |name: &str| {
            bindings
                .get(name)
                .and_then(|expr| {
                    shared::plain_config_object(expr, &bindings, &mut Default::default())
                })
                .is_some_and(filtered)
        };
        story
            && program.body.iter().any(|stmt| match stmt {
                Statement::ExportDeclaration(export) => {
                    let Declaration::VariableDeclaration(vars) = &export.declaration else {
                        return false;
                    };
                    vars.declarations.iter().any(|var| {
                        var.id
                            .any_binding_identifiers(&mut |id| exported(id.name.as_str()))
                    })
                }
                Statement::ExportNamedDeclaration(export) if !export.export_kind.is_type() => {
                    export.specifiers.iter().any(|item| {
                        !item.export_kind.is_type()
                            && exported(&crate::ast::module_export_name(&item.local))
                    })
                }
                _ => false,
            })
    })
    .unwrap_or(true)
}

fn uncertain(tags: &Expression<'_>, source: &str) -> bool {
    let Expression::ArrayExpression(list) = tags else {
        return true;
    };
    list.elements.iter().any(|item| {
        item.as_expression()
            .and_then(|expr| shared::optional_string(expr, source))
            .is_none_or(|tag| matches!(tag.as_str(), "!test" | "skip"))
    })
}
