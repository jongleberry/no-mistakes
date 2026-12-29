//! An uncertain replacement matters only if restoring its original calls
//! changes the rule result. Never publish the speculative findings.
use super::{super::findings::CallerFindings, Cuts, Path};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

impl Cuts {
    pub(super) fn unclear_preload(&self, path: &Path) -> bool {
        self.conditional.contains(path) || self.opaque.contains(path)
    }

    fn possible(&self) -> Self {
        let mut possible = self.clone();
        possible.probe = true;
        // An unconditional preload still prevents module initialization
        // even if we cannot establish what its factory returns.
        possible
            .blocked
            .retain(|path| !self.conditional.contains(path));
        possible
            .sites
            .retain(|offset| !self.uncertain_sites.contains(offset));
        possible
    }
}

pub(in super::super) fn evaluate_group(
    cuts: &Cuts,
    diagnostics: &mut AnalysisDiagnostics,
    callers: &mut CallerFindings,
    mut evaluate: impl FnMut(&Cuts, &mut CallerFindings) -> anyhow::Result<(AnalysisDiagnostics, bool)>,
) -> anyhow::Result<bool> {
    let mut group = CallerFindings::default();
    let (certain, helper_gap) = evaluate(cuts, &mut group)?;
    let mut gap = cuts.gap;
    if !gap
        && (cuts.setup.uncertain()
            || cuts
                .local_modules
                .as_ref()
                .is_some_and(super::loads::Modules::uncertain)
            || !cuts.bodies.is_empty()
            || helper_gap
            || !cuts.uncertain_sites.is_empty()
            || !cuts.conditional.is_empty())
    {
        let mut extra = CallerFindings::default();
        let (possible, _) = evaluate(&cuts.possible(), &mut extra)?;
        let known: std::collections::BTreeSet<_> =
            certain.findings.iter().chain(&certain.advisories).collect();
        gap = extra.adds_sites(&group)
            || possible
                .findings
                .iter()
                .chain(&possible.advisories)
                .any(|f| !known.contains(f));
    }
    callers.merge(group);
    diagnostics.append(certain);
    Ok(gap)
}
