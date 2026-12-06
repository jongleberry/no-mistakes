use super::super::lex::{CaseArm, Word};
use super::frames::Frame;
use rustc_hash::FxHashSet;

mod patterns;

pub(super) use patterns::{
    extract_derivation, extract_single_var, has_catchall, subject_vars_from_header,
};

pub(super) struct ResolvedUnset {
    pub names: FxHashSet<String>,
    pub case_insensitive: bool,
}

pub(super) trait CaseUnsetCtx {
    fn resolve(&self, var: &str) -> Option<ResolvedUnset>;
    fn invalidate_arithmetic(&mut self, var: Option<&str>);
    fn invalidate(&mut self, var: &str) {
        self.invalidate_arithmetic(Some(var));
    }
}

impl CaseUnsetCtx for Vec<Frame<'_>> {
    fn resolve(&self, var: &str) -> Option<ResolvedUnset> {
        for frame in self.iter().rev() {
            match frame {
                Frame::Group(group) if group.isolated || group.enters_function => return None,
                Frame::Case(case) => {
                    if let Some(resolved) = case.resolve_unset(var) {
                        return Some(resolved);
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn invalidate_arithmetic(&mut self, var: Option<&str>) {
        for frame in self.iter_mut().rev() {
            match frame {
                Frame::Group(group) if group.isolated || group.enters_function => return,
                Frame::Case(case) => case.invalidate_var(var),
                _ => {}
            }
        }
    }
}

type CarriedCase = (Option<FxHashSet<String>>, Vec<(String, bool)>, bool);

pub(super) struct CaseLiterals {
    initial_vars: Vec<(String, bool)>,
    arm_vars: Vec<(String, bool)>,
    arm_literals: Option<FxHashSet<String>>,
    arm_nocasematch: bool,
    carried: Option<CarriedCase>,
    in_arm: bool,
}

impl CaseLiterals {
    pub fn new(subject_vars: Vec<(String, bool)>) -> Self {
        Self {
            initial_vars: subject_vars,
            arm_vars: Vec::new(),
            arm_literals: None,
            arm_nocasematch: false,
            carried: None,
            in_arm: false,
        }
    }

    pub fn pattern(&mut self, words: &[Word<'_>], already_exhaustive: bool, nocasematch: bool) {
        let pat = patterns::literal_case_patterns(words);
        let carried = self.carried.take();
        if already_exhaustive {
            let (lits, vars, ci) = carried.unwrap_or_default();
            self.arm_literals = lits;
            self.arm_vars = vars;
            self.arm_nocasematch = ci;
        } else if let Some((carried_lits, carried_vars, carried_ci)) = carried {
            self.arm_literals = match (carried_lits, pat) {
                (Some(mut a), Some(b)) => {
                    a.extend(b);
                    Some(a)
                }
                _ => None,
            };
            self.arm_vars = self
                .initial_vars
                .iter()
                .filter_map(|(name, exact)| {
                    carried_vars
                        .iter()
                        .find(|(n, _)| n == name)
                        .map(|(_, c_exact)| (name.clone(), *exact && *c_exact))
                })
                .collect();
            self.arm_nocasematch = carried_ci || nocasematch;
        } else {
            self.arm_literals = pat;
            self.arm_vars = self.initial_vars.clone();
            self.arm_nocasematch = nocasematch;
        }
        self.in_arm = true;
    }

    pub fn arm_end(&mut self, kind: CaseArm, leaving: bool) {
        if !self.in_arm {
            return;
        }
        if !leaving {
            match kind {
                CaseArm::Break | CaseArm::TestNext => self.carried = None,
                CaseArm::Fallthrough => {
                    self.carried = Some((
                        self.arm_literals.clone(),
                        self.arm_vars.clone(),
                        self.arm_nocasematch,
                    ));
                }
            }
        } else if matches!(kind, CaseArm::Break | CaseArm::TestNext) {
            self.carried = None;
        }
        self.in_arm = false;
        self.arm_literals = None;
        self.arm_vars.clear();
        self.arm_nocasematch = false;
    }

    pub fn invalidate_var(&mut self, var: Option<&str>) {
        if self.in_arm {
            self.arm_vars
                .retain(|(name, _)| var.is_some_and(|var| name != var));
        }
    }

    pub fn invalidate_subject_var(&mut self, var: Option<&str>) {
        self.initial_vars
            .retain(|(name, _)| var.is_some_and(|var| name != var));
        self.arm_vars
            .retain(|(name, _)| var.is_some_and(|var| name != var));
        if let Some((_, vars, _)) = &mut self.carried {
            vars.retain(|(name, _)| var.is_some_and(|var| name != var));
        }
    }

    pub fn resolve(&self, var: &str) -> Option<ResolvedUnset> {
        if !self.in_arm {
            return None;
        }
        let names = self
            .arm_literals
            .as_ref()
            .filter(|names| !names.is_empty())?;
        let &(_, exact) = self.arm_vars.iter().find(|(name, _)| name == var)?;
        Some(ResolvedUnset {
            names: names.clone(),
            case_insensitive: !exact || self.arm_nocasematch,
        })
    }
}
