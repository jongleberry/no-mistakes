use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::rules::changed_lines::HeadTree;
use crate::codebase::rules::complexity::{
    collect_reexport_lines, collect_structural_lines, has_ambiguous_line_terminators,
    is_ts_js_source,
};
use crate::codebase::ts_source::SourceStore;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::lcov_providers::{self, LcovProvider, LcovProviders};
use no_mistakes_testing_engine::coverage_patch::LcovProviderMode;
use oxc_ast::ast::Program;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) struct BunFileLines {
    pub(super) structural: BTreeSet<u32>,
    pub(super) reexports: BTreeSet<u32>,
}

pub struct PatchReportsRequest<'a> {
    pub root: &'a Path,
    pub facts: Option<&'a CheckFactMap>,
    pub sources: &'a SourceStore,
    pub rule: &'a str,
    pub providers: &'a LcovProviders,
    pub mode: LcovProviderMode,
    pub head: Option<&'a str>,
    pub changed_added: &'a BTreeMap<String, &'a BTreeSet<u32>>,
}

pub struct PatchReports<'a> {
    root: &'a Path,
    facts: Option<&'a CheckFactMap>,
    sources: &'a SourceStore,
    providers: BTreeMap<&'a str, LcovProvider>,
    mode: LcovProviderMode,
    head_tree: Option<(&'a str, Result<HeadTree, String>)>,
    has_head: bool,
    changed_added: &'a BTreeMap<String, &'a BTreeSet<u32>>,
    cache: RefCell<BTreeMap<String, Result<BunFileLines, String>>>,
    unverified: RefCell<BTreeMap<String, (u32, String)>>,
}

impl<'a> PatchReports<'a> {
    pub fn new(
        request: PatchReportsRequest<'a>,
        names: impl Iterator<Item = &'a str> + Clone,
    ) -> anyhow::Result<Self> {
        let providers = lcov_providers::resolve(request.rule, request.providers, names)?;
        let needs_head = request.mode == LcovProviderMode::ExecutableLines
            && providers
                .values()
                .any(|&provider| provider == LcovProvider::Bun);
        let head_tree = match (needs_head, request.head) {
            (true, Some(head)) => Some((
                head,
                HeadTree::open(request.root, head)
                    .map_err(|err| format!("open revision `{head}`: {err}")),
            )),
            _ => None,
        };
        Ok(Self {
            root: request.root,
            facts: request.facts,
            sources: request.sources,
            providers,
            mode: request.mode,
            head_tree,
            has_head: request.head.is_some(),
            changed_added: request.changed_added,
            cache: RefCell::new(BTreeMap::new()),
            unverified: RefCell::new(BTreeMap::new()),
        })
    }

    // Filter before union so other shards keep their own evidence.
    pub fn reconcile(&self, name: &str, file: &str, lines: &mut BTreeMap<u32, u64>) {
        if self.providers.get(name) != Some(&LcovProvider::Bun) {
            return;
        }
        if self.mode == LcovProviderMode::PreserveHits {
            if !self.has_head {
                super::retain_non_structural(self.root, self.facts, file, lines);
            }
            return;
        }
        let Some(&added) = self.changed_added.get(file) else {
            return;
        };
        let Some(&first_line) = added.first() else {
            return;
        };
        let path = RepoPath::resolve_os_path(self.root, file);
        if !is_ts_js_source(&path) || !added.iter().any(|line| lines.contains_key(line)) {
            return;
        }
        let mut cache = self.cache.borrow_mut();
        let entry = cache
            .entry(file.to_owned())
            .or_insert_with(|| self.load_bun_lines(file, &path));
        match entry {
            Ok(bun_lines) => {
                lines.retain(|line, hits| {
                    !bun_lines.reexports.contains(line)
                        && (*hits > 0 || !bun_lines.structural.contains(line))
                });
            }
            Err(reason) => {
                self.unverified
                    .borrow_mut()
                    .entry(file.to_owned())
                    .or_insert_with(|| (first_line, reason.clone()));
            }
        }
    }

    pub fn into_unverified(self) -> BTreeMap<String, (u32, String)> {
        self.unverified.into_inner()
    }

    fn load_bun_lines(&self, file: &str, path: &Path) -> Result<BunFileLines, String> {
        match self.head_tree.as_ref() {
            Some((head, tree)) => load_head_lines(head, tree, file, path),
            None => load_worktree_lines(self.facts, self.sources, path),
        }
    }
}

fn verify_terminators(source: &str) -> Result<(), String> {
    if has_ambiguous_line_terminators(source) {
        return Err(
            "source contains unsupported line terminators (bare CR or Unicode line separator)"
                .to_owned(),
        );
    }
    Ok(())
}

fn load_head_lines(
    head: &str,
    tree: &Result<HeadTree, String>,
    file: &str,
    path: &Path,
) -> Result<BunFileLines, String> {
    let tree = tree.as_ref().map_err(Clone::clone)?;
    let source = tree
        .read_utf8(file)
        .map_err(|err| format!("read revision `{head}`: {err}"))?;
    verify_terminators(&source)?;
    // Isolate from the thread-local request parse cache, which is keyed by worktree path.
    crate::ast::ParsedProgramCache::default()
        .with_program(path, source, collect_bun_lines)
        .map_err(|err| format!("cannot parse source at revision `{head}`: {err}"))
}

fn load_worktree_lines(
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    path: &Path,
) -> Result<BunFileLines, String> {
    let source = match sources.read_path(path) {
        Ok(source) => source,
        Err(err) => return Err(format!("cannot read UTF-8 source: {err}")),
    };
    verify_terminators(&source)?;
    if let Some(file_facts) = facts.and_then(|facts| facts.ts.get(path)) {
        if let Some(err) = &file_facts.parse_error {
            return Err(format!("cannot parse source: {err}"));
        }
        if let (Some(structural), Some(reexports)) = (
            &file_facts.complexity.structural_lines,
            &file_facts.complexity.reexport_lines,
        ) {
            return Ok(BunFileLines {
                structural: structural.clone(),
                reexports: reexports.clone(),
            });
        }
    }
    crate::ast::with_program_observed(path, source, || {}, collect_bun_lines)
        .map_err(|err| format!("cannot parse source: {err}"))
}

fn collect_bun_lines(program: &Program<'_>, source: &str) -> BunFileLines {
    BunFileLines {
        structural: collect_structural_lines(program, source),
        reexports: collect_reexport_lines(program, source).unwrap_or_default(),
    }
}
