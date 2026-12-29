use super::{CheckFactMap, DepGraph, RuleFinding};
use dashmap::DashSet;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::dynamic_imports::{
    framework_export, ReceiverImport,
};
use std::path::{Path, PathBuf};

/// Tentative registrations prevent a definitive "unmocked" finding. Audit
/// only the files actually executed by the selected test and setup closures.
#[derive(Default)]
pub(super) struct ReceiverAudit(
    pub(super) DashSet<PathBuf>,
    pub(super) super::super::checker::TimingGaps,
);

impl ReceiverAudit {
    pub(super) fn record(&self, shared: &CheckFactMap, file: &Path) {
        if shared
            .ts
            .get(file)
            .and_then(|f| f.dynamic_imports.as_ref())
            .is_some_and(|facts| !facts.receiver_imports.is_empty() || !facts.bun.unread.is_empty())
        {
            self.0.insert(file.to_path_buf());
        }
    }

    pub(super) fn findings(
        self,
        root: &Path,
        graph: &DepGraph,
        shared: &CheckFactMap,
    ) -> Vec<RuleFinding> {
        let mut findings = Vec::new();
        for (path, line) in self.1.iter().map(|entry| entry.clone()) {
            let file = relative_slash_path(root, &path);
            findings.push(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: super::super::RULE_ID.to_owned(),
                line,
                message: format!("{file}:{line}: cannot prove Bun mock.module runs before this import. Register unconditionally before loading."),
                file,
                import: None,
                target: Some("unanalyzable".to_owned()),
            });
        }
        for path in self.0 {
            let facts = shared
                .ts
                .get(&path)
                .and_then(|f| f.dynamic_imports.as_ref())
                .expect("only files with receiver imports were recorded");
            for &line in &facts.bun.unread {
                let file = relative_slash_path(root, &path);
                findings.push(RuleFinding {
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                    rule: super::super::RULE_ID.to_owned(),
                    line,
                    message: format!("{file}:{line}: cannot read Bun mock.module registration. Use a literal module name and a factory."),
                    file,
                    import: None,
                    target: Some("unanalyzable".to_owned()),
                });
            }
            for (line, origin) in &facts.receiver_imports {
                if !origin
                    .module
                    .as_deref()
                    .is_some_and(|module| reexported(graph, shared, &path, origin, module))
                {
                    let file = relative_slash_path(root, &path);
                    let receiver = &origin.receiver;
                    let message = match &origin.module {
                        Some(module) => format!("{file}:{line}: cannot verify the imported `{receiver}` mock receiver from `{module}`; import it directly from the test framework"),
                        None => format!("{file}:{line}: cannot verify the `{receiver}` mock receiver; use an immutable binding from the test framework"),
                    };
                    findings.push(RuleFinding {
                        causes: Vec::new(),
                        uncovered_lines: Vec::new(),
                        rule: super::super::RULE_ID.to_string(),
                        line: *line,
                        message,
                        file,
                        import: origin.module.clone(),
                        target: Some("unanalyzable".to_string()),
                    });
                }
            }
        }
        findings.sort();
        findings.dedup();
        findings
    }
}

fn reexported(
    graph: &DepGraph,
    shared: &CheckFactMap,
    file: &Path,
    origin: &ReceiverImport,
    module: &str,
) -> bool {
    let Some(helper) = graph
        .resolved_import_file(file, module)
        .and_then(|path| shared.ts.get(path))
    else {
        return false;
    };
    helper.parse_error.is_none()
        && helper.ts.exported_bindings.iter().any(|export| {
            export.exported == origin.imported
                && export
                    .specifier
                    .as_deref()
                    .is_some_and(|module| framework_export(module, &export.local))
        })
}
