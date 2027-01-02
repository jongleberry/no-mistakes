use super::{read_request_source, shared, with_program, ImportResolution, Path};
use crate::ast::module_export_name;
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
            // An opaque spread or computed key can hide the filter.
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
        let local_filter = |name: &str| {
            bindings
                .get(name)
                .and_then(|expr| {
                    shared::plain_config_object(expr, &bindings, &mut Default::default())
                })
                .map(filtered)
        };
        program.body.iter().any(|stmt| match stmt {
            Statement::ExportDeclaration(export) if story => {
                let Declaration::VariableDeclaration(vars) = &export.declaration else {
                    return false;
                };
                vars.declarations.iter().any(|var| {
                    var.id.any_binding_identifiers(&mut |id| {
                        local_filter(id.name.as_str()).unwrap_or(false)
                    })
                })
            }
            Statement::ExportFromDeclaration(export) if !export.export_kind.is_type() => {
                export.specifiers.iter().any(|item| {
                    !item.export_kind.is_type() && module_export_name(&item.exported) == "default"
                })
            }
            Statement::ExportNamedDeclaration(export) if !export.export_kind.is_type() => {
                export.specifiers.iter().any(|item| {
                    if item.export_kind.is_type() {
                        return false;
                    }
                    let local = module_export_name(&item.local);
                    if module_export_name(&item.exported) == "default" {
                        return local_filter(&local).unwrap_or(true);
                    }
                    // Preview's other exports are helpers, not stories.
                    story && local_filter(&local).unwrap_or(false)
                })
            }
            _ => false,
        })
    })
    // Non-JS stories such as Vue and Svelte components can only
    // provide textual evidence of a tag filter when parsing fails.
    .unwrap_or_else(|_| !story || source.contains("tags"))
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
