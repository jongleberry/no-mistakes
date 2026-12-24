use super::{
    bare_target_matches, build_path, make_finding, target_exists, target_matches, Advice,
    AliasMapping, Anchor, NeededBaseDir, Options, RuleFinding,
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

/// What the `baseDir` that an entry needs means for one alias.
struct Needed<'a> {
    needed: &'a NeededBaseDir,
    /// Where the alias must lead with that `baseDir`.
    proposed: Expected,
    advice: Advice,
    /// The `root` of the mapping, when its folder stays outside that `baseDir`.
    root: String,
}

/// Says what to change for a target that does not match `expected`: the target,
/// the `baseDir` of the rule entry, or either when both can be meant.
fn wrong_target_message(
    anchor: &Anchor,
    (alias, prefix): (&str, &str),
    (target, repo_path): &(&str, Option<String>),
    expected: &Expected,
    needed: Option<&Needed>,
) -> String {
    let must_target = |path: &str| {
        let spelling = anchor.spelling(path);
        format!("{alias} must target {spelling}, not {target}")
    };
    let retarget = must_target(&expected.path);
    let Some(Needed {
        needed,
        proposed,
        advice,
        root,
    }) = needed
    else {
        return retarget;
    };
    // The repository root itself is written as `.`.
    let base_dir = Some(needed.base_dir.as_str())
        .filter(|base_dir| !base_dir.is_empty())
        .unwrap_or(".");
    let written_for = if needed.from_base_url {
        "baseUrl"
    } else {
        "the tsconfig"
    };
    let set_base_dir = format!(
        "set baseDir: {base_dir} in this rule's options, because baseDir is relative to the \
         repository root, not to {written_for}"
    );
    match (advice, proposed.matches(repo_path)) {
        // Another mapping of the entry asks for the new `baseDir`.
        (Advice::ChangeTarget, _) => {
            format!(
                "{retarget}; if you set baseDir: {base_dir}, also set root: {root} for {prefix}"
            )
        }
        (Advice::ChangeBaseDir, true) => format!("keep {alias} at {target} and {set_base_dir}"),
        // Written for the new value, so that it is right once `baseDir` is set.
        (Advice::ChangeBaseDir, false) => must_target(&proposed.path),
        (Advice::Either, true) => {
            format!("{retarget}; or, if {target} is right, keep it and {set_base_dir}")
        }
        (Advice::Either, false) => retarget,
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
    let report =
        |message: String| make_finding(tsconfig_str, line, &format!("{tsconfig_str}: {message}"));

    // Check alias → target direction
    for mapping in &opts.mappings {
        let Some(expected) = Expected::of(alias, mapping, &opts.base_dir) else {
            continue;
        };
        let needed = needed_base_dir.and_then(|needed| {
            Some(Needed {
                needed,
                proposed: Expected::of(alias, mapping, &needed.base_dir)?,
                advice: needed.advice(anchor, mapping),
                root: needed.root_after_change(anchor, mapping),
            })
        });
        for checked in &targets {
            let (target, repo_path) = checked;
            if !expected.matches(repo_path) {
                findings.push(report(wrong_target_message(
                    anchor,
                    (alias, &mapping.prefix),
                    checked,
                    &expected,
                    needed.as_ref(),
                )));
                flagged.push(target);
            } else if opts.check_exists
                && !repo_path.as_deref().is_some_and(|path| {
                    target_exists(&anchor.root, &expected.path, expected.bare, path)
                })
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
