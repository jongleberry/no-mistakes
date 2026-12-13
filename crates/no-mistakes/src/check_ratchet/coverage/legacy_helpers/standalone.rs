use crate::check_ratchet::advisories::{self, SqlFingerprints};
use crate::check_runner::results::advisories::sql::merge_sql;
use crate::codebase::{
    analysis_session::AnalysisSession,
    check_facts::{collect_check_fact_batch_with_session, BatchCheckFactRequest, CheckFactPlan},
    postgres::{
        assign_prepared_embedded_sql_options, configure_prepared_postgres_plan,
        configured_schema_catalog_paths,
    },
    rules::{postgres_sql_shape_policy, RuleFinding},
    ts_resolver::normalize_path,
    ts_source::{relative_slash_path, SourceStore},
};
use crate::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::config::rules::RuleScope;
use no_mistakes_rule_kernel::suppression::{
    suppress_domain_findings_with_sources, SuppressionTarget,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) fn fingerprints(
    root: &Path,
    config: &NoMistakesConfig,
    plan: &CheckFactPlan,
    helpers: &[PathBuf],
    sources: &Arc<SourceStore>,
    session: &AnalysisSession,
) -> Option<BTreeMap<PathBuf, BTreeSet<String>>> {
    if helpers.is_empty() {
        return Some(BTreeMap::new());
    }
    if plan.postgres_live_catalog {
        return None;
    }
    let standalone_config = standalone_shape_config(root, config, helpers)?;
    let mut standalone_plan = CheckFactPlan {
        baseline_ratchet: true,
        postgres_fragments: true,
        query_annotation_catalog: plan.query_annotation_catalog.clone(),
        ..CheckFactPlan::default()
    };
    configure_prepared_postgres_plan(root, &standalone_config, &mut standalone_plan).ok()?;
    assign_prepared_embedded_sql_options(&standalone_config, &mut standalone_plan).ok()?;
    standalone_plan.embedded_sql = !standalone_plan.embedded_sql_options.is_empty();
    standalone_plan.postgres_schema_catalog_paths =
        configured_schema_catalog_paths(&standalone_config, &[postgres_sql_shape_policy::RULE_ID])
            .ok()?;
    let mut maps = collect_check_fact_batch_with_session(
        session,
        vec![BatchCheckFactRequest {
            root: root.to_path_buf(),
            files: helpers.to_vec(),
            graph_files: Vec::new(),
            plan: standalone_plan,
            integration_discovery: Default::default(),
            playwright: None,
            sources: Arc::clone(sources),
        }],
    );
    let mut facts = maps.pop()?;
    facts.enable_baseline_sql_gaps();
    let mut findings = postgres_sql_shape_policy::check_with_files_sources_and_facts(
        root,
        &standalone_config,
        helpers,
        sources,
        &facts,
    )
    .ok()?;
    let mut sql_fps =
        SqlFingerprints::for_rule_findings(root, &facts, &standalone_config, &findings);
    let mut advisories = Vec::new();
    let mut suppressed = Vec::new();
    if standalone_config.rule_is_advisory(postgres_sql_shape_policy::RULE_ID) {
        sql_fps.remember_metadata(&findings);
        suppressed.extend(suppress_findings(root, &mut findings, sources, "rules"));
        advisories.extend(findings);
    }
    let verdicts = facts.sql_verdicts();
    merge_sql(
        &mut advisories,
        root,
        sources,
        &facts,
        &verdicts,
        Some(&mut sql_fps),
    );
    suppressed.extend(suppress_findings(
        root,
        &mut advisories,
        sources,
        "advisories",
    ));
    let sites = advisories::sites(
        root,
        sources,
        &facts,
        &standalone_config,
        &advisories,
        &suppressed,
        &mut sql_fps,
    );
    let mut out: BTreeMap<PathBuf, BTreeSet<String>> = BTreeMap::new();
    for site in sites {
        let path = normalize_path(&crate::config::resolve(root, Path::new(&site.file)));
        let entry = out.entry(path).or_default();
        entry.insert(site.fingerprint);
        entry.extend(site.legacy_fingerprints);
    }
    Some(out)
}

fn standalone_shape_config(
    root: &Path,
    config: &NoMistakesConfig,
    helpers: &[PathBuf],
) -> Option<NoMistakesConfig> {
    let rel_paths: Vec<String> = helpers
        .iter()
        .map(|path| relative_slash_path(root, path))
        .collect();
    let include_value = serde_yaml::to_value(&rel_paths).ok()?;
    let mut standalone = config.clone();
    standalone
        .rules
        .retain(|rule| rule.enabled && rule.rule == postgres_sql_shape_policy::RULE_ID);
    if standalone.rules.is_empty() {
        return None;
    }
    for rule in &mut standalone.rules {
        rule.projects.clear();
        rule.tests = Default::default();
        rule.scope = Some(RuleScope::Repository);
        rule.include = rel_paths.clone();
        rule.exclude.clear();
        if let serde_yaml::Value::Mapping(map) = &mut rule.options {
            map.insert(
                serde_yaml::Value::String("include".into()),
                include_value.clone(),
            );
            map.remove(serde_yaml::Value::String("exclude".into()));
            map.remove(serde_yaml::Value::String("sqlInclude".into()));
            map.remove(serde_yaml::Value::String("sqlIncludeLocked".into()));
        }
    }
    Some(standalone)
}

fn suppress_findings(
    root: &Path,
    findings: &mut Vec<RuleFinding>,
    sources: &SourceStore,
    domain: &'static str,
) -> Vec<crate::codebase::rules::SuppressedFinding> {
    suppress_domain_findings_with_sources(root, findings, sources, |finding| SuppressionTarget {
        domain,
        rule: &finding.rule,
        file: &finding.file,
        line: Some(finding.line),
        reason: &finding.message,
        identity: None,
    })
}
