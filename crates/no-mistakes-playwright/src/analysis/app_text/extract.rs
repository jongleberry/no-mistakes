use super::AppTextVisitor;
use crate::analysis::app_text::AppTextOptions;
use crate::ast;
use crate::facts::text::AppTextTarget;
use crate::selectors::scoped_defaults::collect_scoped_static_identifier_defaults;
use anyhow::Result;
use oxc_ast_visit::Visit;
use std::collections::HashMap;
use std::path::Path;

pub fn extract_app_text_targets(
    root: &Path,
    path: &Path,
    source: &str,
    settings: &AppTextOptions<'_>,
) -> Result<Vec<AppTextTarget>> {
    ast::with_program(path, source, |program, _| {
        extract_app_text_targets_from_program(root, path, source, settings, program)
    })
}

pub fn extract_app_text_targets_from_program(
    root: &Path,
    path: &Path,
    source: &str,
    settings: &AppTextOptions<'_>,
    program: &oxc_ast::ast::Program<'_>,
) -> Vec<AppTextTarget> {
    let scoped_static_identifier_defaults = collect_scoped_static_identifier_defaults(program);
    let mut visitor = AppTextVisitor {
        root,
        path,
        source,
        settings,
        scoped_static_identifier_defaults: &scoped_static_identifier_defaults,
        targets: Vec::new(),
        controls_by_id: HashMap::new(),
        pending_labels: Vec::new(),
        texts_by_id: HashMap::new(),
        hidden_depth: 0,
    };
    visitor.visit_program(program);
    visitor.finish();
    visitor.targets
}
