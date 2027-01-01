//! Unanalyzable setter-escape advisory helpers for `analyze.rs`.

use super::match_pair::{is_quiet_state, resolve_state};
use super::{Issue, IssueKind};
use crate::shared_pending_id::facts::{GuardKind, PropVal, UnitFacts, ValueSource};
use crate::shared_pending_id::link::Link;
use no_mistakes_core::fx::FxHashSet;
use std::path::Path;

pub(super) fn collect_child_guarded(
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
                        matches!(
                            &g.kind,
                            GuardKind::EqRow {
                                source: ValueSource::Prop(p),
                                ..
                            } if p == pname
                        )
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

pub(super) fn report_setter_escapes(
    path: &Path,
    unit: &UnitFacts,
    row_guarded: &FxHashSet<usize>,
    issues: &mut Vec<Issue>,
) {
    if unit.setter_escapes.is_empty() || !unit.has_list_iteration {
        return;
    }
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
