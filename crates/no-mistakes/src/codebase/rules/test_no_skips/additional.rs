//! Project skips and comparable bodies from the same prepared syntax.
use crate::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_testing::test_no_duplicate_bodies::{native, TestBody};
use no_mistakes_rules_testing::test_no_skips::{make_finding, AllowKind, Options};
use std::path::Path;

mod junit;
mod php;
mod python;
mod trees;

pub(in crate::codebase::rules) fn supports(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("py" | "php" | "rb" | "java" | "kt" | "kts")
    )
}

#[derive(Default)]
pub(in crate::codebase::rules) struct Cases {
    pub(in crate::codebase::rules) bodies: Vec<TestBody>,
    skips: Vec<(usize, AllowKind, String)>,
}

impl Cases {
    fn skip(&mut self, line: usize, kind: AllowKind, name: &str) {
        self.skips
            .push((line, kind, format!("test disabled by `{name}`")));
    }

    pub(in crate::codebase::rules) fn findings(
        self,
        file: &str,
        options: &Options,
    ) -> Vec<RuleFinding> {
        self.skips
            .into_iter()
            .filter(|(_, kind, _)| !options.allow.contains(kind))
            .map(|(line, kind, message)| make_finding(file, line, kind, message).1)
            .collect()
    }
}

pub(in crate::codebase::rules) fn collect(
    path: &Path,
    sources: &SourceStore,
) -> Result<Cases, String> {
    let source = crate::codebase::lang_frontends::source_text::read_frontend_source(path, sources)
        .map_err(|e| e.to_string())?;
    if path.extension().is_some_and(|e| e == "py") {
        let module = sources.python_module(path, &source)?;
        return Ok(python::collect(&module, &source));
    }
    let tree = sources.queue_tree(path, &source).ok_or("parser stopped")?;
    if tree.root_node().has_error() {
        return Err("incomplete or invalid test syntax".into());
    }
    Ok(trees::collect(
        tree.root_node(),
        &source,
        path.extension().is_some_and(|e| e == "php"),
    ))
}
