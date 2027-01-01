use no_mistakes_core::codebase::ci_workflows::WorkflowYamlSource;
use no_mistakes_core::codebase::dependencies::graph::TsFactLookup;
use no_mistakes_core::codebase::ts_source::{facts::TsFactPlan, SourceStore};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::finite_set::Target;
use no_mistakes_rule_kernel::suppression::suppress_rule_findings_with_sources;
use no_mistakes_rules_quality::finite_set_consistency::{CallFacts, FiniteSetInputs, LiteralFacts};
use std::{path::Path, sync::Arc};

pub struct PreparedInputs<'a> {
    pub sources: &'a SourceStore,
    pub facts: Option<&'a dyn TsFactLookup>,
}

impl FiniteSetInputs for PreparedInputs<'_> {
    fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        self.sources.read_path(path)
    }

    fn parse_yaml_path(&self, path: &Path) -> Result<Arc<serde_yaml::Value>, String> {
        self.sources
            .parse_workflow_yaml(path)
            .map_err(|error| error.message)
    }

    fn parse_json_path(&self, path: &Path) -> Result<Arc<serde_json::Value>, String> {
        self.sources
            .parse_json_path(path)
            .map_err(|error| error.to_string())
    }

    fn calls(&self, path: &Path) -> Option<CallFacts<'_>> {
        let facts = self.facts?;
        let file = facts.get_ts_facts(path)?;
        Some(CallFacts {
            covered: facts.covers_ts_fact_plan_for_path(
                path,
                TsFactPlan {
                    call_sites: true,
                    ..Default::default()
                },
            ),
            parse_error: file.parse_error.as_deref(),
            call_sites: &file.call_sites,
        })
    }

    fn literal_set(&self, path: &Path, key: &Target) -> Option<LiteralFacts<'_>> {
        let file = self.facts?.get_ts_facts(path)?;
        if let Some(error) = file
            .operational_error
            .as_deref()
            .or(file.parse_error.as_deref())
        {
            return Some(LiteralFacts {
                error: Some((1, error)),
                set: None,
            });
        }
        let set = file.literal_sets.as_ref().and_then(|sets| sets.get(key));
        if let Some(set) = set {
            for field in &set.exclusions {
                let proven = self
                    .facts?
                    .get_ts_facts(&field.module)
                    .filter(|file| file.parse_error.is_none() && file.operational_error.is_none())
                    .and_then(|file| file.literal_shapes.as_ref())
                    .and_then(|shapes| shapes.get(&field.exported))
                    .is_some_and(|keys| !keys.contains(&field.property));
                if !proven {
                    return Some(LiteralFacts {
                        error: Some((
                            set.declaration_line,
                            "cannot prove the imported intersection member omits the property",
                        )),
                        set: None,
                    });
                }
            }
        }
        Some(LiteralFacts { error: None, set })
    }

    fn suppress(&self, root: &Path, findings: &mut Vec<RuleFinding>) {
        suppress_rule_findings_with_sources(root, findings, self.sources);
    }

    fn record_extraction(&self) {
        if let Some(observer) = no_mistakes_core::diagnostics::current() {
            observer.increment("finite_set.extractions", 1);
        }
    }
}
