//! Project skips and comparable bodies from the same prepared syntax.
use crate::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_testing::test_no_duplicate_bodies::{native, TestBody};
use no_mistakes_rules_testing::test_no_skips::{make_finding, AllowKind, Options};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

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
    gaps: Vec<(usize, AllowKind)>,
    skips: Vec<(usize, AllowKind, String)>,
}

impl Cases {
    fn skip(&mut self, line: usize, kind: AllowKind, name: &str) {
        self.skips
            .push((line, kind, format!("test disabled by `{name}`")));
    }

    // Probe an unresolved container for skips without treating its methods as tests.
    fn checkpoint(&self) -> (usize, usize) {
        (self.skips.len(), self.bodies.len())
    }

    fn uncertain(&mut self, (start, bodies): (usize, usize)) {
        self.bodies.truncate(bodies);
        self.gaps.extend(
            self.skips
                .drain(start..)
                .map(|(line, kind, _)| (line, kind)),
        );
    }

    pub(super) fn findings(
        self,
        file: &str,
        options: &Options,
        unknown: &mut Vec<RuleFinding>,
    ) -> Vec<RuleFinding> {
        let message = "Cannot determine whether this skip affects tests because the base class is unresolved. Check the base declaration and test framework.";
        unknown.extend(
            self.gaps
                .into_iter()
                .filter(|(_, kind)| !options.allow.contains(kind))
                .map(|(line, kind)| make_finding(file, line, kind, message).1),
        );
        self.skips
            .into_iter()
            .filter(|(_, kind, _)| !options.allow.contains(kind))
            .map(|(line, kind, message)| make_finding(file, line, kind, message).1)
            .collect()
    }
}

#[derive(Default)]
pub(in crate::codebase::rules) struct Bases {
    parents: BTreeMap<String, Option<String>>,
    files: BTreeMap<PathBuf, PhpFile>,
}
#[derive(Default)]
struct PhpFile {
    names: BTreeMap<usize, String>,
    tests: BTreeSet<usize>,
}

impl Bases {
    pub(in crate::codebase::rules) fn new(files: &[PathBuf], sources: &SourceStore) -> Self {
        let mut bases = Self::default();
        for path in files
            .iter()
            .filter(|p| p.extension().is_some_and(|e| e == "php"))
        {
            let Ok(source) =
                crate::codebase::lang_frontends::source_text::read_frontend_source(path, sources)
            else {
                continue;
            };
            let Some(tree) = sources.queue_tree(path, &source) else {
                continue;
            };
            if tree.root_node().has_error() {
                continue;
            }
            let classes =
                crate::codebase::lang_frontends::phpunit_classes(tree.root_node(), &source);
            bases.parents.extend(classes.bases);
            bases.files.insert(
                path.clone(),
                PhpFile {
                    names: classes.names,
                    tests: classes.tests,
                },
            );
        }
        bases
    }

    fn is_test<'a>(&'a self, mut name: &'a str) -> Option<bool> {
        let mut seen = BTreeSet::new();
        while seen.insert(name) {
            if name == "phpunit.framework.testcase" {
                return Some(true);
            }
            let Some(parent) = self.parents.get(name)? else {
                return Some(false);
            };
            name = parent;
        }
        None
    }
}

pub(in crate::codebase::rules) fn collect(
    bases: &Bases,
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
        bases,
        bases.files.get(path),
    ))
}
