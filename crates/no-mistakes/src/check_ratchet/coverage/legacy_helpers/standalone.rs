use crate::check_ratchet::advisories::{self, SqlFingerprints};
use crate::check_runner::results::advisories::sql::merge_sql;
use crate::codebase::{
    analysis_session::AnalysisSession,
    check_facts::CheckFactMap,
    dependencies::graph::{
        DepGraph, GraphBuildPlan, PreparedCheckFactGraphBuildRequest, PreparedGraphConfig,
    },
    rules::{postgres_sql_shape_policy, RuleFinding},
    ts_resolver::{normalize_path, TsConfig, TsConfigCatalog},
    ts_source::{relative_slash_path, SourceStore},
};
use crate::config::v2::NoMistakesConfig;
use crate::playwright::rules::PreparedPlaywrightRules;
use no_mistakes_rule_kernel::config::rules::RuleScope;
use no_mistakes_rule_kernel::suppression::{
    suppress_domain_findings_with_sources, SuppressionTarget,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[doc(hidden)]
pub struct LegacyOwnerlessGraphInputs<'a> {
    pub root: &'a Path,
    pub tsconfig: &'a TsConfig,
    pub tsconfig_catalog: &'a TsConfigCatalog,
    pub plan: GraphBuildPlan,
    pub config_path: Option<&'a Path>,
    pub facts: &'a CheckFactMap,
    pub playwright: Option<&'a PreparedPlaywrightRules>,
    pub prepared: &'a PreparedGraphConfig,
}

#[doc(hidden)]
pub fn build_legacy_ownerless_graph(
    inputs: LegacyOwnerlessGraphInputs<'_>,
    session: Arc<AnalysisSession>,
) -> Option<Arc<DepGraph>> {
    DepGraph::build_with_prepared_check_facts_and_session(
        PreparedCheckFactGraphBuildRequest {
            root: inputs.root,
            tsconfig: inputs.tsconfig,
            tsconfig_catalog: inputs.tsconfig_catalog,
            plan: inputs.plan,
            files: inputs.facts.graph_file_universe().to_vec(),
            config_path: inputs.config_path,
            facts: inputs.facts,
            playwright: inputs.playwright,
            prepared: inputs.prepared,
        },
        session,
    )
    .ok()
    .map(Arc::new)
}

pub(super) fn fingerprints(
    root: &Path,
    config: &NoMistakesConfig,
    helpers: &[PathBuf],
    facts: &CheckFactMap,
    sources: &SourceStore,
    live_catalog: bool,
) -> Option<BTreeMap<PathBuf, BTreeSet<String>>> {
    if helpers.is_empty() {
        return Some(BTreeMap::new());
    }
    let standalone_config = standalone_shape_config(root, config, helpers)?;
    // Ownerless fingerprints cannot identify the originating shape. A mixed
    // policy must keep its entries if any application needs live evidence.
    if live_catalog
        && standalone_config.rules.iter().any(|rule| {
            (crate::codebase::rules::rule_set::postgres()
                .sql_shape_policy
                .requires_schema_catalog)(rule)
            .unwrap_or(true)
        })
    {
        return None;
    }
    let standalone_facts = facts
        .with_fresh_sql_verdicts()
        .with_fresh_baseline_evidence();
    let mut findings = (crate::codebase::rules::rule_set::postgres()
        .sql_shape_policy
        .run_prepared)(
        root,
        &standalone_config,
        helpers,
        sources,
        &standalone_facts,
    )
    .ok()?;
    let mut sql_fps =
        SqlFingerprints::for_rule_findings(root, &standalone_facts, &standalone_config, &findings);
    let mut advisories = Vec::new();
    let mut suppressed = Vec::new();
    if standalone_config.rule_is_advisory(postgres_sql_shape_policy::RULE_ID) {
        sql_fps.remember_metadata(&findings);
        suppressed.extend(suppress_findings(root, &mut findings, sources, "rules"));
        advisories.extend(findings);
    }
    let verdicts = standalone_facts.sql_verdicts();
    merge_sql(
        &mut advisories,
        root,
        sources,
        &standalone_facts,
        &standalone_config,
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
        &standalone_facts,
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
