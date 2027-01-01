//! Binding-resolved matching for shared pending ID defects and advisories.

mod child;
mod escapes;
mod guard_keys;
mod match_pair;

use super::facts::{ActionCall, GuardKind, RowGuard, UnitFacts, ValueSource};
use super::link::{Link, TargetResolution};
use escapes::{collect_child_guarded, report_setter_escapes};
use guard_keys::GuardKeys;
use match_pair::{check_action_pair, is_globally_locked, resolve_state};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::fx::FxHashSet;

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum IssueKind {
    SharedPendingId {
        release_file: String,
        release_line: usize,
        same_file: bool,
    },
    UnanalyzableAction,
    UnanalyzableChild,
    UnanalyzableKey,
    UnanalyzableHook {
        hook_name: String,
    },
    UnanalyzableSetterEscape {
        state_line: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Issue {
    pub(super) file: PathBuf,
    pub(super) line: usize,
    pub(super) kind: IssueKind,
}

pub(super) fn analyze_file(link: &Link<'_>, path: &Path) -> Vec<Issue> {
    let Some(file_facts) = link.file(path) else {
        return Vec::new();
    };
    let mut issues = Vec::new();
    let mut units: Vec<_> = file_facts.units.values().collect();
    units.sort_by_key(|u| &u.name);
    for unit in units {
        analyze_unit(link, path, unit, &mut issues);
    }
    issues.sort();
    issues.dedup();
    issues
}

fn analyze_unit<'a>(link: &Link<'a>, path: &Path, unit: &'a UnitFacts, issues: &mut Vec<Issue>) {
    let mut distinct_keys = GuardKeys::default();
    let mut row_guarded = FxHashSet::default();
    for guard in &unit.guards {
        let GuardKind::EqRow { source, row_key } = &guard.kind else {
            continue;
        };
        let state = resolve_state(link, path, unit, source);
        distinct_keys.record(guard, source, row_key, state.as_ref());
        let Some(st) = state else {
            continue;
        };
        if guard.in_list
            && st.owner_file == path
            && st.owner_unit.name == unit.name
            && !is_globally_locked(link, path, unit, guard, &st)
        {
            row_guarded.insert(st.state.id);
        }
    }
    collect_child_guarded(link, path, unit, &mut row_guarded);

    for guard in &unit.guards {
        check_unit_guard(link, path, unit, guard, &distinct_keys, issues);
    }
    for child_use in &unit.child_uses {
        child::analyze_child_use(link, path, unit, child_use, issues);
    }
    report_setter_escapes(path, unit, &row_guarded, issues);
}

fn check_unit_guard(
    link: &Link<'_>,
    path: &Path,
    unit: &UnitFacts,
    guard: &RowGuard,
    distinct_keys: &GuardKeys,
    issues: &mut Vec<Issue>,
) {
    let GuardKind::EqRow { source, row_key } = &guard.kind else {
        return;
    };
    let state = resolve_state(link, path, unit, source);
    if !distinct_keys.multi_row(guard, source, state.as_ref()) {
        return;
    }
    let Some(st) = state else {
        if let Some(hook_name) = unresolved_hook_name(link, path, unit, source) {
            issues.push(Issue {
                file: path.to_path_buf(),
                line: guard.line,
                kind: IssueKind::UnanalyzableHook { hook_name },
            });
        }
        return;
    };
    if is_globally_locked(link, path, unit, guard, &st) {
        return;
    }
    let Some(action) = &guard.action else {
        return;
    };
    if match_pair::is_quiet_state(st.state) {
        return;
    }
    let unresolved = match action {
        _ if matches!(row_key, super::facts::RowKey::Unknown) => Some(IssueKind::UnanalyzableKey),
        ActionCall::Unknown => Some(IssueKind::UnanalyzableAction),
        ActionCall::Ref { source, .. }
            if match_pair::resolve_handler_source(link, path, unit, source).is_none() =>
        {
            Some(
                unresolved_hook_name(link, path, unit, source)
                    .map_or(IssueKind::UnanalyzableAction, |hook_name| {
                        IssueKind::UnanalyzableHook { hook_name }
                    }),
            )
        }
        _ => None,
    };
    if let Some(kind) = unresolved {
        issues.push(Issue {
            file: path.to_path_buf(),
            line: guard.line,
            kind,
        });
        return;
    }
    let mut transitions = Vec::new();
    for src in &guard.global_locked_sources {
        match_pair::collect_lock(link, path, unit, src, &st, &mut transitions);
    }
    let Some(result) = check_action_pair(link, path, unit, &st, row_key, action, &transitions)
    else {
        return;
    };
    issues.push(Issue {
        file: path.to_path_buf(),
        line: guard.line,
        kind: match result {
            Err(kind) => kind,
            Ok((owner_file, release_line)) => IssueKind::SharedPendingId {
                release_file: relative_slash_path(link.root(), &owner_file),
                release_line,
                same_file: owner_file == path,
            },
        },
    });
}

fn unresolved_hook_name(
    link: &Link<'_>,
    file: &Path,
    unit: &UnitFacts,
    source: &ValueSource,
) -> Option<String> {
    let ValueSource::HookSlot { call_id, .. } = source else {
        return None;
    };
    let call = unit.hook_calls.get(*call_id)?;
    match link.resolve_target(file, &call.target) {
        TargetResolution::Unresolved { name, .. } => Some(name),
        TargetResolution::Resolved(key) => Some(key.1),
    }
}
