//! Binding-resolved matching for shared pending ID defects and advisories.

mod child;
mod match_pair;

use super::facts::{GuardKind, PropVal, UnitFacts, ValueSource};
use super::link::{Link, TargetResolution};
use match_pair::{check_action_pair, is_globally_locked, is_quiet_state, resolve_state};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::fx::FxHashSet;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum IssueKind {
    SharedPendingId {
        release_file: String,
        release_line: usize,
        same_file: bool,
    },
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
    let mut distinct_keys: BTreeMap<(PathBuf, String, usize), FxHashSet<String>> = BTreeMap::new();
    let mut row_guarded = FxHashSet::default();
    for guard in &unit.guards {
        if let GuardKind::EqRow { source, row_key } = &guard.kind {
            if let Some(st) = resolve_state(link, path, unit, source) {
                distinct_keys
                    .entry((
                        st.owner_file.clone(),
                        st.owner_unit.name.clone(),
                        st.state.id,
                    ))
                    .or_default()
                    .insert(row_key.fingerprint());
                if st.owner_file == path
                    && st.owner_unit.name == unit.name
                    && !is_globally_locked(link, path, unit, guard, &st)
                {
                    row_guarded.insert(st.state.id);
                }
            }
        }
    }
    collect_child_guarded(link, path, unit, &mut row_guarded);

    for guard in &unit.guards {
        let GuardKind::EqRow { source, row_key } = &guard.kind else {
            continue;
        };
        if let Some(st) = resolve_state(link, path, unit, source) {
            let key = (
                st.owner_file.clone(),
                st.owner_unit.name.clone(),
                st.state.id,
            );
            let multi_row = guard.in_list
                || unit.has_list_iteration
                || distinct_keys.get(&key).is_some_and(|ks| ks.len() >= 2);
            if !multi_row || is_globally_locked(link, path, unit, guard, &st) {
                continue;
            }
            if let Some(action) = &guard.action {
                if let Some((owner_file, release_line)) =
                    check_action_pair(link, path, unit, &st, row_key, action)
                {
                    let same_file = owner_file == path;
                    let release_file = relative_slash_path(link.root(), &owner_file);
                    issues.push(Issue {
                        file: path.to_path_buf(),
                        line: guard.line,
                        kind: IssueKind::SharedPendingId {
                            release_file,
                            release_line,
                            same_file,
                        },
                    });
                }
            }
        } else if guard.in_list && guard.action.is_some() && guard.global_locked_sources.is_empty()
        {
            if let Some(hook_name) = unresolved_hook_name(link, path, unit, source) {
                issues.push(Issue {
                    file: path.to_path_buf(),
                    line: guard.line,
                    kind: IssueKind::UnanalyzableHook { hook_name },
                });
            }
        }
    }

    for child_use in &unit.child_uses {
        child::analyze_child_use(link, path, unit, child_use, issues);
    }

    if !unit.setter_escapes.is_empty() && unit.has_list_iteration {
        for esc in &unit.setter_escapes {
            if !row_guarded.contains(&esc.state_id) {
                continue;
            }
            if let Some(st) = unit.states.get(esc.state_id) {
                if !is_quiet_state(st) && !st.has_global_lock_in_ui {
                    issues.push(Issue {
                        file: path.to_path_buf(),
                        line: esc.line,
                        kind: IssueKind::UnanalyzableSetterEscape {
                            state_line: st.line,
                        },
                    });
                }
            }
        }
    }
}

fn collect_child_guarded(
    link: &Link<'_>,
    path: &Path,
    unit: &UnitFacts,
    out: &mut FxHashSet<usize>,
) {
    for child_use in &unit.child_uses {
        for (pname, pval) in &child_use.props {
            match pval {
                PropVal::EqRow { source, .. } => {
                    if let Some(st) = resolve_state(link, path, unit, source) {
                        if st.owner_file == path && st.owner_unit.name == unit.name {
                            out.insert(st.state.id);
                        }
                    }
                }
                PropVal::Source(ValueSource::LocalState(state_id)) => {
                    let Some((_, child_unit)) = link.resolve_unit(path, &child_use.target) else {
                        continue;
                    };
                    let guarded = child_unit.guards.iter().any(|g| {
                        matches!(&g.kind, GuardKind::EqRow { source: ValueSource::Prop(p), .. } if p == pname)
                    });
                    if guarded {
                        out.insert(*state_id);
                    }
                }
                _ => {}
            }
        }
    }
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
        TargetResolution::Resolved(key) => {
            let hook_unit = link.unit(&key)?;
            hook_unit.has_opaque_return.then(|| hook_unit.name.clone())
        }
    }
}
