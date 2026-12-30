use super::NoMistakesConfig;
use crate::config::v2::{schema::TestPlanProjectDependency, test_plan::framework_plans};
use no_mistakes_rule_kernel::paths::{normalize_glob, without_dot_slash};
use regex_syntax::hir::{Class, ClassBytes, Hir, HirKind, Repetition};
use std::borrow::Cow;

pub(super) fn warn(config: &NoMistakesConfig, warnings: &mut Vec<String>) {
    let plans = framework_plans(config);
    for (name, project) in &config.projects {
        // Both full-suite planning and Vitest CI coverage inherit the ordered
        // includes only for true. They never inherit the project's excludes.
        let inherited = plans.iter().any(|(_, plan)| {
            matches!(
                plan.full_suite_triggers.projects.get(name),
                Some(TestPlanProjectDependency::All(true))
            )
        });
        let field = format!("projects.{name}");
        if !inherited {
            inspect(
                warnings,
                &field,
                "include",
                &project.include,
                Scope::Project,
            );
        }
        inspect(
            warnings,
            &field,
            "exclude",
            &project.exclude,
            Scope::Project,
        );
    }
    for (index, command) in config.checks.commands.iter().enumerate() {
        let field = format!("checks.commands[{index}]");
        inspect(
            warnings,
            &field,
            "include",
            &command.include,
            Scope::Command,
        );
        inspect(
            warnings,
            &field,
            "exclude",
            &command.exclude,
            Scope::Command,
        );
    }
}

enum Scope {
    Project,
    Command,
}

fn inspect(warnings: &mut Vec<String>, field: &str, key: &str, values: &[String], scope: Scope) {
    for (index, raw) in values.iter().enumerate() {
        let path = match scope {
            Scope::Project => Cow::Borrowed(without_dot_slash(raw)),
            Scope::Command => Cow::Owned(normalize_glob(raw)),
        };
        let advice = if path.starts_with('!') {
            Cow::Borrowed("treats `!` literally. Use separate include and exclude patterns.")
        } else if key == "exclude" && !path.is_empty() {
            match scope {
                Scope::Project if raw.ends_with('/') => Cow::Borrowed(
                    "does not exclude descendants. End the pattern with `/**` to exclude the subtree.",
                ),
                Scope::Command => match command_exclude_advice(raw, &path) {
                    Some(advice) => advice,
                    None => continue,
                },
                Scope::Project => continue,
            }
        } else {
            continue;
        };
        warnings.push(format!("{field}.{key}[{index}]: `{raw}` {advice}"));
    }
}

#[derive(Clone, Copy)]
struct Tail {
    all_reach_descendants: bool,
    any_reaches_descendants: bool,
    any_ends_with_slash: bool,
}

impl Tail {
    const REACHES: Self = Self {
        all_reach_descendants: true,
        any_reaches_descendants: true,
        any_ends_with_slash: false,
    };

    const fn empty(prev_slash: bool) -> Self {
        Self {
            all_reach_descendants: false,
            any_reaches_descendants: false,
            any_ends_with_slash: prev_slash,
        }
    }
}

fn command_exclude_advice(raw: &str, normalized: &str) -> Option<Cow<'static, str>> {
    let glob = globset::Glob::new(normalized).ok()?;
    let hir = regex_syntax::ParserBuilder::new()
        .utf8(false)
        .build()
        .parse(glob.regex())
        .ok()?;
    let status = tail(&hir, false);
    if !((raw.ends_with('/') && !status.all_reach_descendants) || status.any_ends_with_slash) {
        return None;
    }
    if !status.any_reaches_descendants && !status.any_ends_with_slash {
        Some(Cow::Owned(format!(
            "does not exclude descendants. Use `{normalized}/**` to exclude the subtree."
        )))
    } else {
        Some(Cow::Borrowed(
            "does not exclude descendants for every branch. End each directory pattern with `/**` to exclude its subtree.",
        ))
    }
}

fn tail(hir: &Hir, prev_slash: bool) -> Tail {
    match hir.kind() {
        HirKind::Empty => Tail::empty(prev_slash),
        HirKind::Literal(lit) => Tail::empty(lit.0.ends_with(b"/")),
        HirKind::Concat(parts) => tail_slice(parts, prev_slash),
        HirKind::Alternation(branches) => {
            let mut combined = Tail {
                all_reach_descendants: true,
                any_reaches_descendants: false,
                any_ends_with_slash: false,
            };
            for branch in branches {
                let status = tail(branch, prev_slash);
                combined.all_reach_descendants &= status.all_reach_descendants;
                combined.any_reaches_descendants |= status.any_reaches_descendants;
                combined.any_ends_with_slash |= status.any_ends_with_slash;
            }
            combined
        }
        HirKind::Repetition(rep) if is_descendant_repetition(rep) => Tail::REACHES,
        HirKind::Repetition(rep) => {
            let inner = tail(&rep.sub, prev_slash);
            Tail::empty(inner.any_ends_with_slash || (rep.min == 0 && prev_slash))
        }
        HirKind::Class(_) | HirKind::Look(_) | HirKind::Capture(_) => Tail::empty(false),
    }
}

fn tail_slice(parts: &[Hir], prev_slash: bool) -> Tail {
    let Some((last, prefix)) = parts.split_last() else {
        return Tail::empty(prev_slash);
    };
    if matches!(last.kind(), HirKind::Look(_) | HirKind::Empty) {
        return tail_slice(prefix, prev_slash);
    }
    if matches!(last.kind(), HirKind::Repetition(rep) if is_descendant_repetition(rep)) {
        return Tail::REACHES;
    }
    let prefix_slash = last.properties().minimum_len() == Some(0)
        && tail_slice(prefix, prev_slash).any_ends_with_slash;
    tail(last, prefix_slash)
}

fn is_descendant_repetition(rep: &Repetition) -> bool {
    rep.max.is_none()
        && matches!(
            rep.sub.kind(),
            HirKind::Class(Class::Bytes(bytes))
                if class_contains_byte(bytes, b'/') && class_contains_byte(bytes, b'a')
        )
}

fn class_contains_byte(bytes: &ClassBytes, needle: u8) -> bool {
    bytes
        .ranges()
        .iter()
        .any(|range| range.start() <= needle && needle <= range.end())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "dialect_tests.rs"]
mod tests;
