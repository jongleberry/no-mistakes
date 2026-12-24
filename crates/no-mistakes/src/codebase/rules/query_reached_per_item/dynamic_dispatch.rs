//! A runtime-chosen function has no call trace, so the rule cannot clear it.
use super::traces::Pending;
use super::{relative_slash_path, CheckFactMap, Options, RuleFinding, TsFactLookup, RULE_ID};
use crate::codebase::rules::path_filter::RulePathFilter;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::finding::FindingCause;
use std::path::Path;

pub(super) fn collect(
    root: &Path,
    policy: Unanalyzable,
    options: &Options,
    facts: &CheckFactMap,
    filter: &RulePathFilter,
) -> Vec<Pending> {
    if policy == Unanalyzable::Ignore || options.effects.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for path in facts.graph_file_universe() {
        let Some(ts) = facts.get_ts_facts(path) else {
            continue;
        };
        if ts.parse_error.is_some() || ts.operational_error.is_some() || !filter.is_match(path) {
            continue;
        }
        for call in &ts.per_item_calls {
            if !call.dynamic_dispatch
                || call.bounded_batch
                || (options.exempt_capped_cursor_page_reads && call.capped_cursor_page_read)
            {
                continue;
            }
            let file = relative_slash_path(root, path);
            let line = call.line as usize;
            // Causes mark an advisory; a `report` finding carries none.
            let causes = match policy {
                Unanalyzable::Advise => vec![FindingCause {
                    kind: "unresolved-dispatch",
                    file: file.clone(),
                    line: Some(line),
                    callee: Some(call.callee.clone()),
                    detail: "the called function is chosen at runtime".to_string(),
                }],
                _ => Vec::new(),
            };
            let finding = RuleFinding {
                rule: RULE_ID.to_string(),
                file,
                line,
                message: format!(
                    "cannot verify {RULE_ID}: the {} call `{}` chooses its function at runtime, so it may reach a configured effect sink; call the functions by name (for example from a `switch`), or add a justified suppression",
                    call.construct, call.callee
                ),
                import: Some(call.callee.clone()),
                target: Some("unanalyzable".to_string()),
                causes,
                uncovered_lines: Vec::new(),
            };
            found.push(Pending::new(call.offset, finding));
        }
    }
    found
}
