use super::{read_request_source, shared, with_program, ImportResolution, Path};
use crate::integration_tests::project_config::build_globset;
use oxc_ast::ast::{Expression, ObjectProperty};
use oxc_ast_visit::{walk, Visit};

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
    let mut found = preview.is_some_and(has_filter);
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
        found = found || has_filter(path);
    });
    if discovery.is_some() {
        stories.sort();
        (stories, found)
    } else {
        (patterns, found)
    }
}

fn has_filter(path: &Path) -> bool {
    let Ok(source) = read_request_source(path) else {
        return true;
    };
    if !source.contains("tags") {
        return false;
    }
    with_program(path, &source, |program, source| {
        let mut visitor = Tags {
            source,
            uncertain: false,
        };
        visitor.visit_program(program);
        visitor.uncertain
    })
    .unwrap_or(true)
}

struct Tags<'a> {
    source: &'a str,
    uncertain: bool,
}
impl<'a> Visit<'a> for Tags<'_> {
    fn visit_object_property(&mut self, property: &ObjectProperty<'a>) {
        if shared::property_key_name(&property.key).as_deref() == Some("tags") {
            self.uncertain |= match &property.value {
                Expression::ArrayExpression(list) => list.elements.iter().any(|item| {
                    item.as_expression()
                        .and_then(|expr| shared::optional_string(expr, self.source))
                        .is_none_or(|tag| matches!(tag.as_str(), "!test" | "skip"))
                }),
                _ => true,
            };
        }
        walk::walk_object_property(self, property);
    }
}
