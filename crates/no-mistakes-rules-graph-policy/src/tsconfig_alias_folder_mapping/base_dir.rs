use super::mapping::Expected;
use super::{build_path, target_exists, AliasMapping, Anchor, Options};
use std::collections::BTreeMap;
use std::path::Path;

pub(super) const BASE_URL: &str = "baseUrl";

/// The option that makes wrong targets of one mapping right.
pub(super) struct OptionFix {
    /// The mapping leads below this folder once the option is set.
    pub(super) base_dir: String,
    /// `baseDir: web`, or `root: web/src for @app`.
    pub(super) option: String,
    /// What the configured value was relative to instead of the repository root.
    pub(super) written_for: &'static str,
    /// The mapped folder exists only where the option leads, or baseDir is outside the repository.
    pub(super) only_there: bool,
}

/// A folder that `baseDir` can have been relative to.
struct Candidate {
    configured: String,
    base_dir: String,
    written_for: &'static str,
    /// The configured `baseDir` already names this folder, so it was written
    /// from the root unless the disk shows otherwise: the repository path
    /// `web/src/*` in `web/tsconfig.json` would else ask for `web/web/src`.
    written_from_root: bool,
}

/// What the targets of one mapping and the disk say about a candidate.
struct Verdict {
    has_alias: bool,
    /// Targets that are wrong today and right with the candidate.
    corrected: usize,
    /// A target that is right today would become wrong.
    breaks: bool,
    exists_now: bool,
    exists_there: bool,
}

impl Verdict {
    fn only_there(&self) -> bool {
        self.exists_there && !self.exists_now
    }

    /// Whether the disk leaves both readings open.
    fn undecided(&self) -> bool {
        self.exists_there == self.exists_now
    }

    fn needs_option(&self, candidate: &Candidate) -> bool {
        let may_be_meant =
            self.undecided() && !self.breaks && (self.exists_there || !candidate.written_from_root);
        self.corrected > 0 && (self.only_there() || may_be_meant)
    }

    /// Whether the mapping can move with a new `baseDir`. An undecided one can
    /// only when nobody else depends on that choice.
    fn moves_with_base_dir(&self, only_alias: bool) -> bool {
        let free = !self.has_alias || only_alias;
        !self.breaks && (self.only_there() || self.undecided() && free)
    }
}

impl Candidate {
    fn new(folder: &str, configured: &str, written_for: &'static str) -> Self {
        let folder = build_path(&[folder]);
        Self {
            configured: configured.to_owned(),
            base_dir: build_path(&[&folder, configured]),
            written_for,
            written_from_root: Path::new(configured).starts_with(&folder),
        }
    }

    fn judge(
        &self,
        anchor: &Anchor,
        paths: &BTreeMap<String, Vec<String>>,
        mapping: &AliasMapping,
    ) -> Verdict {
        let folder_exists = |base: &str| anchor.has_folder(&build_path(&[base, &mapping.root]));
        let mut verdict = Verdict {
            has_alias: false,
            corrected: 0,
            breaks: false,
            exists_now: folder_exists(&self.configured),
            // No target can match below a `baseDir` outside the repository.
            exists_there: folder_exists(&self.base_dir)
                || Path::new(&self.configured).starts_with(".."),
        };
        for (alias, targets) in paths {
            let (Some(now), Some(there)) = (
                Expected::of(alias, mapping, &self.configured),
                Expected::of(alias, mapping, &self.base_dir),
            ) else {
                continue;
            };
            verdict.has_alias = true;
            for target in targets {
                let repo_path = anchor.repo_path(target);
                // A mapping can name a file, such as `env.ts` for `root: env`.
                let exists = |expected: &Expected| {
                    repo_path.as_deref().is_some_and(|path| {
                        target_exists(&anchor.root, &expected.path, expected.bare, path)
                    })
                };
                match (now.matches(&repo_path), there.matches(&repo_path)) {
                    (true, false) => {
                        verdict.breaks = true;
                        verdict.exists_now |= exists(&now);
                    }
                    (false, true) => {
                        verdict.corrected += 1;
                        verdict.exists_there |= exists(&there);
                    }
                    _ => {}
                }
            }
        }
        verdict
    }
}

/// The option each mapping needs, in the order of `opts.mappings`. `None` when
/// the wrong targets of the mapping have to change.
///
/// Each mapping is decided for itself. `baseDir` serves all of them, so it is
/// named only when the whole entry moves with it; otherwise a mapping gets a
/// `root` of its own, which leaves the others as they are.
pub(super) fn option_fixes(
    anchor: &Anchor,
    paths: &BTreeMap<String, Vec<String>>,
    opts: &Options,
) -> Vec<Option<OptionFix>> {
    let configured = build_path(&[&opts.base_dir]);
    let targets_for = if anchor.has_base_url {
        BASE_URL
    } else {
        "the tsconfig"
    };
    let judged: Vec<(Candidate, Vec<Verdict>)> = [
        (anchor.config_folder(), "the tsconfig"),
        (anchor.targets_folder(), targets_for),
    ]
    .into_iter()
    .filter_map(|(folder, written_for)| {
        let candidate = Candidate::new(&folder?, &configured, written_for);
        let judge = |mapping| candidate.judge(anchor, paths, mapping);
        let verdicts = opts.mappings.iter().map(judge).collect();
        Some((candidate, verdicts))
    })
    .collect();

    // The candidate that explains most targets; on a tie the tsconfig's folder.
    let best = |corrected: &dyn Fn(&Candidate, &[Verdict]) -> usize| {
        judged
            .iter()
            .rev()
            .filter(|(candidate, verdicts)| corrected(candidate, verdicts) > 0)
            .max_by_key(|(candidate, verdicts)| corrected(candidate, verdicts))
    };
    let needed = |candidate: &Candidate, verdict: &Verdict| {
        usize::from(verdict.needs_option(candidate)) * verdict.corrected
    };
    let whole_entry = best(&|candidate, verdicts| {
        let only_alias = verdicts.iter().filter(|verdict| verdict.has_alias).count() == 1;
        let moves = |verdict: &Verdict| verdict.moves_with_base_dir(only_alias);
        let corrected = verdicts.iter().map(|verdict| needed(candidate, verdict));
        usize::from(verdicts.iter().all(moves)) * corrected.sum::<usize>()
    });
    let fix = |(index, mapping): (usize, &AliasMapping)| {
        let (candidate, verdicts) = whole_entry
            .or_else(|| best(&|candidate, verdicts| needed(candidate, &verdicts[index])))?;
        let option = if whole_entry.is_some() {
            // The repository root itself is written as `.`.
            format!("baseDir: {}", anchor.relative("", &candidate.base_dir))
        } else {
            let folder = build_path(&[&candidate.base_dir, &mapping.root]);
            let root = anchor.relative(&configured, &folder);
            format!("root: {root} for {}", mapping.prefix)
        };
        Some(OptionFix {
            base_dir: candidate.base_dir.clone(),
            option,
            written_for: candidate.written_for,
            only_there: verdicts[index].only_there(),
        })
    };
    opts.mappings.iter().enumerate().map(fix).collect()
}
