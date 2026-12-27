mod summary;
mod syntax;

use no_mistakes_rule_kernel::source_access::RuleSources;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use syntax::{commands, Effect};

#[derive(Clone, Copy, Default)]
struct Summary {
    unresolved: bool,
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

#[derive(Clone, Copy)]
pub(super) struct Checkout {
    pub(super) available: bool,
    pub(super) pristine: bool,
}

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
        checkout: Checkout,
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
        let mut truncated = false;
        // An intervening step may have replaced a script. Its original contents
        // can still warn of runner writes, but cannot prove successful execution.
        let mut known_cwd = checkout.pristine;
        for (index, node) in nodes.iter().enumerate() {
            let Effect::Source(path) = &node.effect else {
                if checkout.available
                    && !self.optimistic.get()
                    && node.sources.iter().any(|path| {
                        self.summary(path, cwd, lookup, visible, 0)
                            .is_some_and(|s| s.runner_file)
                    })
                {
                    self.uncertain.set(true);
                    uncertainty = Some(Uncertainty::RunnerFile);
                }
                known_cwd &= matches!(node.effect, Effect::Print);
                continue;
            };
            let raw = &run[node.span.clone()];
            let summary = path
                .as_deref()
                .filter(|_| checkout.available && (bash || raw.starts_with('.')))
                .and_then(|path| self.summary(path, cwd, lookup, visible, 0));
            // A possible write survives even when the shell prefix no longer
            // proves the cwd or the enforcement scan discarded the suffix.
            if summary.is_some_and(|s| s.runner_file) && !self.optimistic.get() {
                self.uncertain.set(true);
                uncertainty = Some(Uncertainty::RunnerFile);
            }
            if truncated {
                continue;
            }
            result.push_str(&run[offset..syntax::source_start(run, &nodes, index)]);
            offset = node.span.end;
            let later = index + 1 < nodes.len();
            let known = summary.filter(|s| known_cwd && !s.unresolved);
            if known.is_none_or(|s| s.options && later) && !self.optimistic.get() {
                self.uncertain.set(true);
                uncertainty.get_or_insert(Uncertainty::Shell);
                // A discarded suffix can mask a failed AND-list.
                result.push_str(if later { "true\ntrue" } else { "true" });
                truncated = true;
                continue;
            }
            let effect = known.unwrap_or_default();
            result.push_str(match effect.exit {
                Some(true) => "exit 1",
                Some(false) => "exit 0",
                None if effect.failed => "false",
                None => "true",
            });
        }
        if !truncated {
            result.push_str(&run[offset..]);
        }
        (result, uncertainty)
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
