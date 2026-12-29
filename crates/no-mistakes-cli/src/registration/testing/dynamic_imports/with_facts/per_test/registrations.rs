use super::super::super::{ast, checker::Coverage};
use super::{HashSet, Path, PathBuf, Request};
use no_mistakes_ts_facts::extract::ImportKind;
use std::collections::HashMap;

pub(super) struct Registrations {
    pub(super) bun: bool,
    pub(super) certain: HashSet<PathBuf>,
    pub(super) possible: Option<HashSet<PathBuf>>,
    pub(super) preloaded: HashSet<PathBuf>,
    pub(super) before: HashMap<PathBuf, Coverage>,
}

impl Registrations {
    pub(super) fn coverage(
        &self,
        facts: &ast::TestFacts,
        offsets: &[Vec<u32>],
        resolve: impl Fn(&[String]) -> HashSet<PathBuf>,
    ) -> Option<Coverage> {
        if !self.bun
            && facts.bun.registrations.is_empty()
            && self.possible.as_ref() == Some(&self.certain)
        {
            return None;
        }
        Some(Coverage::for_uses(
            &self.certain,
            self.possible.as_ref(),
            offsets,
            |pos, maybe| facts.bun.covered(pos, maybe, &resolve),
        ))
    }
}

// Dependencies evaluate in declaration order, before their importer. Record the
// registrations visible on entry so a later sibling cannot cover an eager load.
pub(super) fn collect(
    request: &Request<'_>,
    file: &Path,
    mocks: &HashSet<PathBuf>,
    resolve: impl Fn(&[String], &Path) -> HashSet<PathBuf>,
) -> Registrations {
    let mut result = Registrations {
        bun: request.bun,
        certain: mocks.clone(),
        possible: Some(mocks.clone()),
        before: HashMap::new(),
        preloaded: HashSet::new(),
    };
    if !request.bun {
        result.possible = Some(super::super::bun::possible_preloads(
            request.shared,
            request.setup_files,
            mocks,
            &resolve,
        ));
        return result;
    }
    // The setup summary describes the end of preload execution. Replay Bun
    // registrations below so an earlier dependency sees only prior mocks.
    for setup in request.setup_files {
        if let Some(facts) = request
            .shared
            .ts
            .get(setup)
            .and_then(|ts| ts.dynamic_imports.as_ref())
        {
            for target in resolve(&facts.bun.deferred(), setup) {
                if !request.manual_mocks.contains(&target) {
                    result.certain.remove(&target);
                }
            }
        }
    }
    result.possible = Some(result.certain.clone());
    let mut seen = HashSet::new();
    let mut pending = vec![(file, false)];
    pending.extend(
        request
            .setup_files
            .iter()
            .rev()
            .map(|path| (path.as_path(), false)),
    );
    let mut changed = false;
    while let Some((path, exit)) = pending.pop() {
        let Some(ts) = request.shared.ts.get(path) else {
            continue;
        };
        if !exit {
            if path == file && !request.setup_files.is_empty() {
                result
                    .preloaded
                    .extend(seen.iter().copied().map(Path::to_owned));
                for setup in request.setup_files {
                    result.preloaded.remove(setup);
                }
            }
            if !seen.insert(path) {
                continue;
            }
            pending.push((path, true));
            for import in ts
                .ts
                .imports
                .iter()
                .rev()
                .filter(|i| i.kind == ImportKind::Static)
            {
                if let Some(target) = request.graph.resolved_import_file(path, &import.specifier) {
                    if request.visible_files.contains(target) && !result.certain.contains(target) {
                        pending.push((target, false));
                    }
                }
            }
            continue;
        }
        if path == file {
            break;
        }
        let Some(facts) = &ts.dynamic_imports else {
            continue;
        };
        if !facts.dynamic_imports.is_empty() || !facts.bun.loader_calls.is_empty() {
            result.before.insert(
                path.to_owned(),
                Coverage {
                    certain: result.certain.clone(),
                    possible: result.possible.clone(),
                },
            );
        }
        if facts.bun.registrations.is_empty() {
            continue;
        }
        changed = true;
        request.audit.record(request.shared, path);
        let active = |maybe| {
            facts
                .bun
                .covered(&[u32::MAX], maybe, |names| resolve(names, path))
        };
        result.certain.extend(active(false).unwrap_or_default());
        if let Some(possible) = &mut result.possible {
            if let Some(names) = active(true) {
                possible.extend(names);
            } else {
                result.possible = None;
            }
        }
    }
    if !changed {
        result.before.clear();
    }
    result
}

// A replacement cuts the original module only if every load from this importer is mocked.
#[derive(Default)]
pub(super) struct Cuts {
    mocked: HashSet<PathBuf>,
    real: HashSet<PathBuf>,
}

impl Cuts {
    pub(super) fn record(
        &mut self,
        import: &ast::DynamicImport,
        coverage: Option<&Coverage>,
        resolve: impl Fn(&[String]) -> HashSet<PathBuf>,
    ) {
        let Some(name) = &import.specifier else {
            return;
        };
        for path in resolve(std::slice::from_ref(name)) {
            if coverage.is_some_and(|active| active.certain.contains(&path)) {
                self.mocked.insert(path);
            } else {
                self.real.insert(path);
            }
        }
    }

    pub(super) fn finish(mut self) -> HashSet<PathBuf> {
        self.mocked.retain(|path| !self.real.contains(path));
        self.mocked
    }
}
