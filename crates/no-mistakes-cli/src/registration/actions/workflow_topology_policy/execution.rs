use super::inventory::PreparedInventory;
use super::{locations, malformed, Options, RULE_ID};
use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::rules::file_diagnostics;
use no_mistakes_core::codebase::workflow_topology::model::DiagnosticCode;
use no_mistakes_core::config::v2::{NoMistakesConfig, Unanalyzable};
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rules_actions::workflow_topology_policy::{
    evaluate, evaluate_call_bindings, secret_inventory, MergeAvailability,
};
use std::path::Path;

fn resolve_unanalyzable(
    config: &NoMistakesConfig,
    rule: &no_mistakes_core::config::v2::schema::RuleDef,
) -> Result<Unanalyzable> {
    let explicit = rule.options.get("unanalyzable").is_some() || config.unanalyzable.is_some();
    if explicit {
        Ok(config.effective_rule_analysis(rule)?.unanalyzable)
    } else {
        Ok(Unanalyzable::Advise)
    }
}

#[doc(hidden)]
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    session: Option<&AnalysisSession>,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    inputs: &no_mistakes_core::codebase::ci_workflows::PreparedWorkflowTopologyInputs,
    config_path: Option<&Path>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut output = AnalysisDiagnostics::default();
    let unlocated = malformed::unlocated_merge_findings(inputs.topology());
    let availability = MergeAvailability::new(inputs.topology());
    // The strictest application that needs reusable files decides unreadable ones.
    let mut reusable: Option<Unanalyzable> = None;
    let mut reusable_messages: Vec<&str> = Vec::new();
    let mut locations = locations::Locations::default();
    let mut with_custom_message = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let opts: Options = rule.try_rule_options()?;
        let unanalyzable = resolve_unanalyzable(config, rule)?;
        if opts.forbid_reusable_workflow_concurrency {
            let policy = config.effective_rule_analysis(rule)?.unanalyzable;
            reusable = Some(reusable.map_or(policy, |current| current.stricter(policy)));
            if policy == Unanalyzable::Advise {
                if let Some(message) = rule.message.as_deref().map(str::trim_ascii) {
                    if !message.is_empty() && !reusable_messages.contains(&message) {
                        reusable_messages.push(message);
                    }
                }
            }
        }
        let entries =
            no_mistakes_core::codebase::rules::host::config_entries(root, config, sources, rule);
        let first_finding = output.findings.len();
        let first_advisory = output.advisories.len();
        let topology_findings = evaluate(inputs.topology(), &opts, &availability)?;
        let inventory = opts
            .secret_inventory
            .as_ref()
            .map(|options| options.compile())
            .transpose()?;
        output
            .findings
            .extend(locations.locate(root, sources, &entries, topology_findings));
        let call_bindings =
            evaluate_call_bindings(inputs.topology(), &inputs.workflow_documents, &opts);
        output
            .findings
            .extend(locations.locate(root, sources, &entries, call_bindings.findings));
        for finding in locations.locate(root, sources, &entries, call_bindings.unanalyzable) {
            output.unanalyzable(unanalyzable, finding);
        }
        if let Some(inventory) = inventory {
            let authored = config
                .rules
                .iter()
                .position(|entry| std::ptr::eq(entry, rule))
                .and_then(|index| {
                    config.config_provenance.origin(
                        &no_mistakes_rule_kernel::validate_options::ConfigPath::default()
                            .key("rules")
                            .index(index),
                    )
                });
            output.findings.extend(secret_inventory::lint(
                root,
                &PreparedInventory { inputs, sources },
                &inventory,
                authored.map(|(path, _)| path).or(config_path),
            ));
        }
        if let Some(message) = &rule.message {
            for finding in &mut output.advisories[first_advisory..] {
                finding.message = with_message(Some(message), std::mem::take(&mut finding.message));
            }
            for mut finding in output.findings.split_off(first_finding) {
                finding.message = with_message(Some(message), std::mem::take(&mut finding.message));
                with_custom_message.push(finding);
            }
        }
        if !unlocated.is_empty() {
            let mut uncertainty =
                file_diagnostics::route_application(config, rule, unlocated.clone(), |_| true)?;
            output.findings.append(&mut uncertainty.findings);
            output.advisories.append(&mut uncertainty.advisories);
        }
    }
    // Two entries with the same message and generated text still collapse into one finding.
    no_mistakes_rule_kernel::finding::join_targets(&mut with_custom_message);
    output.findings.append(&mut with_custom_message);
    if let Some(policy) = reusable {
        for diagnostic in &inputs.topology().diagnostics {
            if diagnostic.code == DiagnosticCode::MalformedWorkflow {
                match policy {
                    Unanalyzable::Advise | Unanalyzable::Ignore => {
                        // Unjudged all the same: its disable comments are not unused.
                        if let Some(session) = session {
                            let file = Path::new(&diagnostic.workflow_path);
                            session.record_check_file_analysis_gap(RULE_ID, file);
                        }
                        let mut advisory = malformed::advisory(diagnostic);
                        for message in reusable_messages.iter().rev() {
                            advisory.message =
                                with_message(Some(message), std::mem::take(&mut advisory.message));
                        }
                        output.unanalyzable(policy, advisory);
                    }
                    _ => malformed::report_malformed(diagnostic, session)?,
                }
            }
        }
    }
    if !defer_suppression {
        for findings in [&mut output.findings, &mut output.advisories] {
            no_mistakes_rule_kernel::suppression::suppress_rule_findings_with_sources(
                root, findings, sources,
            );
        }
    }
    Ok(no_mistakes_rule_kernel::file_diagnostics::sorted(output))
}
