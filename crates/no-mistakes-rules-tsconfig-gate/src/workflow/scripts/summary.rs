use super::{commands, Effect, Lookup, Scripts, Summary};
use crate::command_scan::normalize_repo_relative;
use std::{collections::BTreeSet, path::Path};

impl Scripts<'_> {
    pub(super) fn summary(
        &self,
        path: &str,
        cwd: &str,
        lookup: Lookup,
        visible: &BTreeSet<String>,
        depth: usize,
    ) -> Option<Summary> {
        // Even a default runner PATH can shadow an extensionless name such as env.
        let bare = !path.contains('/');
        if depth >= 32
            || (bare
                && (!lookup.bare || Path::new(path).extension().is_none_or(|ext| ext.is_empty())))
            || path.ends_with('/')
        {
            return None;
        }
        let relative = normalize_repo_relative(path)?;
        let file = normalize_repo_relative(&format!("{cwd}/{relative}"))?;
        if !visible.contains(&file) {
            return None;
        }
        // Nested source paths resolve from the shell's cwd, not the parent file.
        let key = (file.clone(), cwd.to_owned(), lookup);
        if let Some(summary) = self.summaries.borrow().get(&key) {
            return *summary;
        }
        self.summaries.borrow_mut().insert(key.clone(), None);
        // None makes affected registrations unanalyzable, including nested read errors.
        // ast-grep-ignore: no-discarded-source-read
        let Ok(text) = self.sources.read_path(&self.root.join(file)) else {
            return None;
        };
        let mut summary = Summary::default();
        let nodes = commands(&text, false)?;
        for node in nodes {
            summary.unresolved |= summary.failed;
            summary.runner_file |= node.writes
                || node.sources.iter().any(|path| {
                    self.summary(path, cwd, lookup, visible, depth + 1)
                        .is_some_and(|s| s.runner_file)
                });
            match node.effect {
                Effect::Print => {}
                Effect::Options => summary.options = true,
                Effect::RunnerFile => summary.runner_file = true,
                Effect::Source(Some(path)) if lookup.bash || text[node.span].starts_with('.') => {
                    let Some(nested) = self.summary(&path, cwd, lookup, visible, depth + 1) else {
                        summary.unresolved = true;
                        continue;
                    };
                    summary.unresolved |= nested.unresolved;
                    summary.options |= nested.options;
                    summary.runner_file |= nested.runner_file;
                    summary.exit = nested.exit;
                    summary.failed = nested.failed;
                }
                Effect::Exit(failed) => summary.exit = Some(failed),
                Effect::Return(failed) => {
                    summary.failed = failed;
                    break;
                }
                Effect::False => summary.failed = true,
                _ => summary.unresolved = true,
            }
            if summary.exit.is_some() {
                break;
            }
        }
        self.summaries.borrow_mut().insert(key, Some(summary));
        Some(summary)
    }
}
