use super::policy::diagnostic_bytes_with_custom_message;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::suppression::DisableDirective;
use rustc_hash::FxHashSet;

pub(super) const SUPPRESSION_AUDIT_MESSAGE: &str = "A container image diagnostic matched this directive after the suppression audit detail budget was exhausted.";

#[derive(Default)]
pub(super) struct SuppressedBudget {
    bytes: usize,
    used: FxHashSet<(std::mem::Discriminant<DisableDirective>, u32)>,
}

impl SuppressedBudget {
    pub(super) fn exhausted_for(&self, directive: DisableDirective, budget: usize) -> bool {
        self.bytes >= budget && self.used.contains(&directive_key(directive))
    }

    pub(super) fn retain_with_custom_message(
        &mut self,
        directive: DisableDirective,
        mut staged: AnalysisDiagnostics,
        budget: usize,
        custom_message: Option<&str>,
        diagnostics: &mut AnalysisDiagnostics,
    ) {
        let first_use = self.used.insert(directive_key(directive));
        self.bytes = self
            .bytes
            .saturating_add(diagnostic_bytes_with_custom_message(
                &staged.findings,
                custom_message,
            ))
            .saturating_add(diagnostic_bytes_with_custom_message(
                &staged.advisories,
                custom_message,
            ));
        if self.bytes <= budget {
            diagnostics.append(staged);
        } else if first_use {
            if let Some(finding) = staged.findings.pop() {
                diagnostics.findings.push(audit_match(finding));
            } else if let Some(advisory) = staged.advisories.pop() {
                diagnostics.advisories.push(audit_match(advisory));
            }
        }
    }
}

fn audit_match(mut finding: RuleFinding) -> RuleFinding {
    finding.message = SUPPRESSION_AUDIT_MESSAGE.to_owned();
    finding.target = None;
    finding
}

fn directive_key(directive: DisableDirective) -> (std::mem::Discriminant<DisableDirective>, u32) {
    let line = match directive {
        DisableDirective::File { line }
        | DisableDirective::Line { line }
        | DisableDirective::NextLine { line } => line,
    };
    (std::mem::discriminant(&directive), line)
}
