mod syntax;

use crate::command_scan::normalize_repo_relative;
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use syntax::{commands, Effect};

#[derive(Clone, Copy, Default)]
struct Summary {
    options: bool,
    runner_file: bool,
    exit: Option<bool>,
    failed: bool,
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
struct Lookup {
    bash: bool,
    bare: bool,
}

type Summaries = BTreeMap<(String, String, Lookup), Option<Summary>>;

pub(super) enum Uncertainty {
    Shell,
    RunnerFile,
}

pub(super) struct Scripts<'a> {
    root: &'a Path,
    sources: &'a dyn RuleSources,
    summaries: RefCell<Summaries>,
    uncertain: Cell<bool>,
    optimistic: Cell<bool>,
}

impl<'a> Scripts<'a> {
    pub(super) fn new(root: &'a Path, sources: &'a dyn RuleSources) -> Self {
        Self {
            root,
            sources,
            summaries: RefCell::default(),
            uncertain: Cell::default(),
            optimistic: Cell::default(),
        }
    }

    pub(super) fn retry(&self) -> bool {
        self.optimistic.set(true);
        self.uncertain.get()
    }

    // The optimistic pass identifies candidate projects only. It can never
    // grant coverage, including through needs or reusable workflow calls.
    pub(super) fn resolve(
        &self,
        run: &str,
        cwd: &str,
        shell: Option<&str>,
        checked_out: bool,
        custom_path: bool,
        visible: &BTreeSet<String>,
    ) -> (String, Option<Uncertainty>) {
        if !run.contains("source") && !run.contains(". ") && !run.contains(".\t") {
            return (run.to_owned(), None);
        }
        let Some(nodes) = commands(run, true) else {
            return (run.to_owned(), None);
        };
        let bash = shell.is_none_or(|s| s.split_whitespace().next() == Some("bash"));
        let lookup = Lookup {
            bash,
            bare: bash && !custom_path,
        };
        let mut result = String::new();
        let mut offset = 0;
        let mut uncertainty = None;
        let mut known_cwd = checked_out;
        for (index, node) in nodes.iter().enumerate() {
            let Effect::Source(path) = &node.effect else {
                known_cwd &= matches!(node.effect, Effect::Print);
                continue;
            };
            result.push_str(&run[offset..syntax::source_start(run, &nodes, index)]);
            offset = node.span.end;
            let raw = &run[node.span.clone()];
            let summary = path
                .as_deref()
                .filter(|_| known_cwd && (bash || raw.starts_with('.')))
                .and_then(|path| self.summary(path, cwd, lookup, visible, 0));
            let later = index + 1 < nodes.len();
            if summary.is_none() || summary.is_some_and(|s| s.runner_file || (s.options && later)) {
                self.uncertain.set(true);
                if !self.optimistic.get() {
                    if summary.is_some_and(|s| s.runner_file) {
                        uncertainty = Some(Uncertainty::RunnerFile);
                    }
                    uncertainty.get_or_insert(Uncertainty::Shell);
                    if summary.is_none_or(|s| s.options && later) {
                        // A discarded suffix can mask a failed AND-list.
                        // Keep that list nonterminal for the enforcement scan.
                        result.push_str(if later { "true\ntrue" } else { "true" });
                        return (result, uncertainty);
                    }
                }
            }
            let effect = summary.unwrap_or_default();
            result.push_str(match effect.exit {
                Some(true) => "exit 1",
                Some(false) => "exit 0",
                None if effect.failed => "false",
                None => "true",
            });
        }
        result.push_str(&run[offset..]);
        (result, uncertainty)
    }

    fn summary(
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
            if summary.failed {
                return None;
            }
            match node.effect {
                Effect::Print => {}
                Effect::Options => summary.options = true,
                Effect::RunnerFile => summary.runner_file = true,
                Effect::Source(Some(path)) if lookup.bash || text[node.span].starts_with('.') => {
                    let nested = self.summary(&path, cwd, lookup, visible, depth + 1)?;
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
                _ => return None,
            }
            if summary.exit.is_some() {
                break;
            }
        }
        self.summaries.borrow_mut().insert(key, Some(summary));
        Some(summary)
    }
}

// Unknown commands can replace any file, including a nested script. Only
// carry checkout contents across steps whose commands cannot write files.
pub(super) fn preserves_checkout(run: &str) -> bool {
    commands(run, false).is_some_and(|nodes| {
        nodes.iter().all(|node| {
            matches!(
                node.effect,
                Effect::Print | Effect::Exit(_) | Effect::Return(_) | Effect::False
            )
        })
    })
}
