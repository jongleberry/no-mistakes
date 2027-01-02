use super::{model::rows, CheckResults};
use no_mistakes::codebase::rules::rule_skills::{skill_pointers, SkillPointer};

/// The rules skills that cover this run's blocking and advisory rule findings.
pub fn skills(results: &CheckResults) -> Vec<SkillPointer> {
    skill_pointers(
        rows(&results.rules, &results.query_gaps.blocking)
            .chain(rows(&results.advisories, &results.query_gaps.advising))
            .flat_map(|finding| finding.rules().iter().map(String::as_str)),
    )
}

pub fn json_value(results: &CheckResults) -> serde_json::Value {
    let CheckResults {
        partial,
        baseline_ratchet,
        baseline_sites: _,
        incomplete_unused_directive_paths: _,
        incomplete,
        react,
        queues,
        rules,
        integration,
        runner_config_deadlines,
        codebase,
        warnings,
        analysis_warning_count: _,
        analysis_fallbacks,
        advisories,
        query_gaps,
        template_hints: _,
        unprefixed_advisories: _,
        postgres_lock_inventory_configured_once: _,
        sql_verdicts,
        sql_skipped_statements,
        include_sql_verdicts,
        origins: _,
        suppressed,
        include_suppressed,
        timings,
        unproven_member_query_sql,
        unproven_member_query_sites,
        accepted_bounds,
        skipped_rules,
    } = results;
    let _ = timings;
    let mut value = serde_json::json!({
        "react": react,
        "queues": queues,
        "rules": rows(rules, &query_gaps.blocking).collect::<Vec<_>>(),
        "integration": integration,
        "codebase": codebase,
        "warnings": warnings,
        "advisories": rows(advisories, &query_gaps.advising).collect::<Vec<_>>(),
    });
    let skills = skills(results);
    if !skills.is_empty() {
        value["skills"] = serde_json::json!(skills);
    }
    if let Some(report) = baseline_ratchet {
        value["baselineRatchet"] = serde_json::json!(report);
    }
    if !incomplete.is_empty() {
        value["incomplete"] = serde_json::json!(incomplete);
    }
    if !analysis_fallbacks.is_empty() {
        value["analysisFallbacks"] = serde_json::json!(analysis_fallbacks);
    }
    if let Some(evidence) = runner_config_deadlines {
        value["runnerConfigDeadlines"] = serde_json::to_value(evidence)
            .expect("finite declared deadline evidence serialization never fails");
    }
    if *include_sql_verdicts {
        value["sqlVerdicts"] = serde_json::to_value(sql_verdicts)
            .expect("SQL verdicts contain only serializable evidence");
        if !sql_skipped_statements.is_empty() {
            value["sqlSkippedStatements"] = serde_json::json!(sql_skipped_statements);
        }
    }
    if *include_suppressed {
        value["suppressed"] = serde_json::to_value(suppressed)
            .expect("suppression accounting serialization never fails");
    }
    if *unproven_member_query_sql > 0 {
        value["unprovenMemberQuerySql"] = serde_json::json!(unproven_member_query_sql);
        value["unprovenMemberQuerySites"] = serde_json::json!(unproven_member_query_sites);
    }
    if !accepted_bounds.is_empty() {
        value["acceptedBounds"] = serde_json::to_value(accepted_bounds)
            .expect("accepted statement bounds contain only serializable fields");
    }
    if *partial {
        value["partial"] = true.into();
    }
    if *partial || !skipped_rules.is_empty() {
        value["skippedRules"] = serde_json::to_value(skipped_rules)
            .expect("skipped rules contain only serializable fields");
    }
    // Dependency feature unification can switch serde_json maps from sorted
    // storage to insertion-ordered storage. Keep the public report stable in
    // either configuration, including keys in nested finding objects.
    value.sort_all_objects();
    value
}
