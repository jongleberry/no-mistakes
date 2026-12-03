use super::policy::diagnostic_bytes;
use crate::fx::FxHashSet;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::suppression::DisableDirective;

#[derive(Default)]
pub(super) struct SuppressedBudget {
    bytes: usize,
    used: FxHashSet<(std::mem::Discriminant<DisableDirective>, u32)>,
}

impl SuppressedBudget {
    pub(super) fn exhausted_for(&self, directive: DisableDirective, budget: usize) -> bool {
        self.bytes >= budget && self.used.contains(&directive_key(directive))
    }

    pub(super) fn retain(
        &mut self,
        directive: DisableDirective,
        mut staged: AnalysisDiagnostics,
        budget: usize,
        diagnostics: &mut AnalysisDiagnostics,
    ) {
        let first_use = self.used.insert(directive_key(directive));
        self.bytes = self.bytes
            .saturating_add(diagnostic_bytes(&staged.findings))
            .saturating_add(diagnostic_bytes(&staged.advisories));
        if self.bytes <= budget {
            diagnostics.append(staged);
        } else if first_use {
            // Keep one suppressed finding for the unused-directive audit (docs/rules/container-image-policy.md).
            if let Some(finding) = staged.findings.pop() {
                diagnostics.findings.push(finding);
            } else if let Some(advisory) = staged.advisories.pop() {
                diagnostics.advisories.push(advisory);
            }
        }
    }
}

fn directive_key(directive: DisableDirective) -> (std::mem::Discriminant<DisableDirective>, u32) {
    let line = match directive {
        DisableDirective::File { line }
        | DisableDirective::Line { line }
        | DisableDirective::NextLine { line } => line,
    };
    (std::mem::discriminant(&directive), line)
}
