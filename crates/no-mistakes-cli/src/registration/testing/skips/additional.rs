//! Project skips and comparable bodies from the same prepared syntax.
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_testing::test_no_duplicate_bodies::{native, TestBody};
use no_mistakes_rules_testing::test_no_skips::{make_finding, AllowKind, Options};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod gaps;
mod junit;
mod php;
mod python;
mod trees;

pub(in crate::registration::testing) fn supports(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("py" | "php" | "rb" | "java" | "kt" | "kts")
    )
}

#[derive(Default)]
pub(in crate::registration::testing) struct Cases {
    pub(in crate::registration::testing) bodies: Vec<TestBody>,
    body_gaps: BTreeMap<usize, &'static str>,
    skip_gaps: BTreeMap<usize, &'static str>,
    gaps: Vec<(usize, AllowKind)>,
    skips: Vec<(usize, AllowKind, String)>,
}

impl Cases {
    fn skip(&mut self, line: usize, kind: AllowKind, name: &str) {
        self.skips
            .push((line, kind, format!("test disabled by `{name}`")));
    }

    pub(super) fn findings(
        self,
        file: &str,
        options: &Options,
        unknown: &mut Vec<RuleFinding>,
    ) -> Vec<RuleFinding> {
        unknown.extend(gaps::findings(self.skip_gaps, file, super::RULE_ID));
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
pub(in crate::registration::testing) struct Bases {
    python: python::Index,
    used_traits: BTreeSet<String>,
    parents: BTreeMap<String, Option<String>>,
    files: BTreeMap<PathBuf, PhpFile>,
}
#[derive(Default)]
struct PhpFile {
    traits: BTreeMap<usize, String>,
    names: BTreeMap<usize, String>,
    tests: BTreeSet<usize>,
}

impl Bases {
    pub(in crate::registration::testing) fn new(
        root: &Path,
        files: &[PathBuf],
        sources: &SourceStore,
        extra: &[String],
    ) -> Self {
        let mut bases = Self {
            python: python::Index::new(root, files, sources, extra),
            ..Self::default()
        };
        let mut uses = Vec::new();
        for path in files
            .iter()
            .filter(|p| p.extension().is_some_and(|e| e == "php"))
        {
            let Ok(source) =
                no_mistakes_core::codebase::lang_frontends::source_text::read_frontend_source(
                    path, sources,
                )
            else {
                continue;
            };
            let Some(tree) = sources.queue_tree(path, &source) else {
                continue;
            };
            if tree.root_node().has_error() {
                continue;
            }
            let classes = no_mistakes_core::codebase::lang_frontends::phpunit_classes(
                tree.root_node(),
                &source,
            );
            uses.extend(classes.uses);
            bases.parents.extend(classes.bases);
            bases.files.insert(
                path.clone(),
                PhpFile {
                    traits: classes.traits,
                    names: classes.names,
                    tests: classes.tests,
                },
            );
        }
        for (owner, name) in uses {
            if bases.is_test(&owner) != Some(false) {
                bases.used_traits.insert(name);
            }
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

pub(in crate::registration::testing) fn collect(
    bases: &Bases,
    path: &Path,
    sources: &SourceStore,
) -> Result<Cases, String> {
    let source = no_mistakes_core::codebase::lang_frontends::source_text::read_frontend_source(
        path, sources,
    )
    .map_err(|e| e.to_string())?;
    if path.extension().is_some_and(|e| e == "py") {
        let module = sources.python_module(path, &source)?;
        return Ok(python::collect(&module, &source, &bases.python, path));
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
