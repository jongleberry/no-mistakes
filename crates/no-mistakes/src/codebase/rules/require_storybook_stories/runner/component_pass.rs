use super::allow::AllowAudits;
use super::super::types::Component;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

pub(super) struct ComponentSets<'a> {
    pub covered: &'a BTreeSet<String>,
    pub boundary_files: &'a HashSet<PathBuf>,
    pub direct: &'a BTreeSet<String>,
    pub unsuppressed_component_keys: &'a HashSet<String>,
}

pub(super) struct ComponentPassMode {
    pub incomplete: bool,
    pub visible_error: bool,
    pub low: bool,
    pub unanalyzable_policy: Unanalyzable,
    pub defer_suppression: bool,
}

pub(super) fn component_findings(
    components: Vec<Component>,
    sets: ComponentSets<'_>,
    audits: &AllowAudits,
    mode: ComponentPassMode,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    let ComponentSets {
        covered,
        boundary_files,
        direct,
        unsuppressed_component_keys,
    } = sets;
    let ComponentPassMode {
        incomplete,
        visible_error,
        low,
        unanalyzable_policy,
        defer_suppression,
    } = mode;
    let mut findings = Vec::new();
    let mut unanalyzable = Vec::new();
    for component in components {
        if covered.contains(&component.key)
            || (!component.explicit
                && boundary_files.contains(&component.file)
                && !direct.contains(&component.key))
        {
            continue;
        }
        let component_exception = audits.component_index(&component.key);
        let file_exceptions = audits.file_matches(&component.project_file);
        if component_exception.is_some() || !file_exceptions.is_empty() {
            let low_unanalyzable = low && (!direct.is_empty() || !component.explicit);
            let produces_output = !incomplete || !visible_error;
            let unanalyzable_output = if incomplete {
                produces_output
            } else {
                low_unanalyzable
            };
            let suppresses_output = produces_output
                && (!unanalyzable_output || unanalyzable_policy != Unanalyzable::Ignore);
            if (defer_suppression || unsuppressed_component_keys.contains(&component.key))
                && suppresses_output
            {
                if let Some(index) = component_exception {
                    audits.mark_component(index);
                }
                for index in file_exceptions {
                    audits.mark_file(index);
                }
            }
            continue;
        }
        if let Some(session) = session.filter(|_| incomplete) {
            session.record_check_file_analysis_gap(super::RULE_ID, &component.file);
        }
        if !defer_suppression && !unsuppressed_component_keys.contains(&component.key) {
            continue;
        }
        if incomplete {
            unanalyzable.extend(
                (!visible_error)
                    .then(|| super::super::diagnostics::incomplete_component(component)),
            );
            continue;
        }
        // Without story seeds, only implicit components need boundary analysis.
        if low && (!direct.is_empty() || !component.explicit) {
            unanalyzable.push(super::super::effort::unanalyzable(component));
            continue;
        }
        findings.push(super::super::effort::missing(component));
    }
    (findings, unanalyzable)
}
