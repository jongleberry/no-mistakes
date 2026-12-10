use super::CatalogCheckProjection;
use crate::codebase::rules::RuleFinding;
use crate::config::v2::NoMistakesConfig;

impl CatalogCheckProjection {
    pub fn merge_alternate_findings(
        primary: &mut Vec<RuleFinding>,
        mut alternate: Vec<RuleFinding>,
        config: &NoMistakesConfig,
    ) {
        let observed: std::collections::BTreeSet<_> = alternate.iter().collect();
        let shared: std::collections::BTreeSet<_> = primary
            .iter()
            .filter(|finding| observed.contains(finding))
            .cloned()
            .collect();
        alternate.retain(|finding| !shared.contains(finding));
        for finding in primary.iter_mut() {
            if config.rule_configured(&finding.rule) && !shared.contains(finding) {
                finding.message.insert_str(0, "[sql] ");
            }
        }
        for finding in &mut alternate {
            finding.message.insert_str(0, "[database] ");
        }
        primary.extend(alternate);
    }
}
