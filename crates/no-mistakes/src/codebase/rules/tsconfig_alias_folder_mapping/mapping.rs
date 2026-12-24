use super::{
    bare_target_matches, build_path, make_finding, target_exists, target_matches, AliasMapping, Anchor,
    NeededBaseDir,
    Options,
    RuleFinding,
};

/// What `alias` names below `prefix`: empty for the bare prefix, `None` when the
/// alias belongs to another prefix.
fn alias_suffix<'a>(alias: &'a str, prefix: &str) -> Option<&'a str> {
    if alias == prefix {
        return Some("");
    }
    alias.strip_prefix(prefix)?.strip_prefix('/')
}

/// Where `mapping` says `alias` must lead.
pub(super) struct Expected {
    path: String,
    bare: bool,
}

impl Expected {
    pub(super) fn of(alias: &str, mapping: &AliasMapping, base_dir: &str) -> Option<Self> {
        let suffix = alias_suffix(alias, &mapping.prefix)?;
        Some(Self {
            path: build_path(&[base_dir, &mapping.root, suffix]),
            bare: suffix.is_empty(),
        })
    }

    pub(super) fn matches(&self, repo_path: &Option<String>) -> bool {
        repo_path.as_deref().is_some_and(|repo_path| {
            if self.bare {
                bare_target_matches(&self.path, repo_path)
            } else {
                target_matches(&self.path, repo_path)
            }
        })
    }
}

/// Says what to change for a target that does not match `expected`: the target,
/// the `baseDir` of the rule entry, or either when both can be meant.
/// `needed` is the `baseDir` the entry needs, with what it expects of `alias`.
fn wrong_target_message(
    anchor: &Anchor,
    alias: &str,
    (target, repo_path): &(&str, Option<String>),
    expected: &Expected,
    needed: Option<&(&NeededBaseDir, Expected)>,
) -> String {
    // Once `baseDir` has to change for certain, the other targets of the entry
    // are written for the new value, so that one pass fixes them all.
    let path = match needed {
        Some((needed, proposed)) if needed.certain => &proposed.path,
        _ => &expected.path,
    };
    let spelling = anchor.spelling(path);
    let retarget = format!("{alias} must target {spelling}, not {target}");
    let Some((needed, _)) = needed.filter(|(_, proposed)| proposed.matches(repo_path)) else {
        return retarget;
    };
    // The repository root itself is written as `.`.
    let base_dir = Some(needed.base_dir.as_str())
        .filter(|base_dir| !base_dir.is_empty())
        .unwrap_or(".");
    let set_base_dir = format!(
        "set baseDir: {base_dir} in this rule's options, because baseDir is relative to the \
         repository root, not to the tsconfig"
    );
    if needed.certain {
        format!("keep {alias} at {target} and {set_base_dir}")
    } else {
        format!("{retarget}; or, if {target} is right, keep it and {set_base_dir}")
    }
}

pub(super) fn check_alias(
    anchor: &Anchor,
    tsconfig_str: &str,
    line: usize,
    alias: &str,
    targets: &[String],
    opts: &Options,
    needed_base_dir: Option<&NeededBaseDir>,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    let mut flagged: Vec<&str> = Vec::new();
    let targets: Vec<(&str, Option<String>)> = targets
        .iter()
        .map(|target| (target.as_str(), anchor.repo_path(target)))
        .collect();
    let report = |message: String| {
        make_finding(tsconfig_str, line, &format!("{tsconfig_str}: {message}"))
    };

    // Check alias → target direction
    for mapping in &opts.mappings {
        let Some(expected) = Expected::of(alias, mapping, &opts.base_dir) else {
            continue;
        };
        let needed = needed_base_dir
            .and_then(|needed| Some((needed, Expected::of(alias, mapping, &needed.base_dir)?)));
        for checked in &targets {
            let (target, repo_path) = checked;
            if !expected.matches(repo_path) {
                findings.push(report(wrong_target_message(
                    anchor,
                    alias,
                    checked,
                    &expected,
                    needed.as_ref(),
                )));
                flagged.push(target);
            } else if opts.check_exists
                && !repo_path
                    .as_deref()
                    .is_some_and(|path| target_exists(&anchor.root, &expected.path, expected.bare, path))
            {
                findings.push(report(format!(
                    "{alias} targets {target}, which does not exist on disk"
                )));
                flagged.push(target);
            }
        }
    }

    // An alias with a right target for its own prefix is not asked to use another
    // prefix. Its other targets are reported above.
    let valid = opts.mappings.iter().any(|mapping| {
        Expected::of(alias, mapping, &opts.base_dir).is_some_and(|expected| {
            targets
                .iter()
                .any(|(_, repo_path)| expected.matches(repo_path))
        })
    });

    // Check target → alias direction
    for mapping in &opts.mappings {
        if valid || alias_suffix(alias, &mapping.prefix).is_some() {
            continue;
        }
        let folder = format!("{}/", build_path(&[&opts.base_dir, &mapping.root]));
        for (target, repo_path) in &targets {
            let belongs = repo_path
                .as_deref()
                .is_some_and(|path| path.starts_with(&folder));
            if belongs && !flagged.contains(target) {
                findings.push(report(format!(
                    "{alias} must use prefix {}, not target {target} directly",
                    mapping.prefix
                )));
                flagged.push(target);
            }
        }
    }

    findings
}
