use super::{BTreeMap, Cases, RuleFinding};
use no_mistakes_rules_testing::test_no_duplicate_bodies::native::JudgedBodies;

pub(super) fn findings(
    gaps: BTreeMap<usize, &'static str>,
    file: &str,
    rule: &str,
) -> Vec<RuleFinding> {
    gaps.into_iter()
        .map(|(line, message)| RuleFinding {
            rule: rule.into(),
            file: file.into(),
            line,
            message: message.into(),
            import: None,
            target: Some("unanalyzable".into()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        })
        .collect()
}

impl Cases {
    pub(super) fn unresolved_base(&mut self, line: usize) {
        self.body_gaps.insert(line, "Cannot resolve the base class. Test bodies in this class were not compared. Check the base declaration.");
    }

    pub(super) fn uncertain_skips(&mut self, start: usize) {
        self.gaps.extend(
            self.skips
                .drain(start..)
                .map(|(line, kind, _)| (line, kind)),
        );
    }

    pub(in crate::registration::testing) fn judged(self, file: &str, rule: &str) -> JudgedBodies {
        JudgedBodies {
            bodies: self.bodies,
            unknown: findings(self.body_gaps, file, rule),
        }
    }

    pub(super) fn checkpoint(&self) -> (usize, usize) {
        (self.skips.len(), self.bodies.len())
    }

    // Keep one diagnostic per container even if multiple methods were excluded.
    pub(super) fn uncertain(
        &mut self,
        (start, bodies): (usize, usize),
        line: usize,
        is_trait: bool,
    ) {
        if self.bodies.len() > bodies {
            self.bodies.truncate(bodies);
            if is_trait {
                self.body_gaps.insert(line, "Cannot determine which PHPUnit trait methods are imported. Review these test bodies manually.");
            } else {
                self.unresolved_base(line);
            }
        }
        if is_trait && self.skips.len() > start {
            self.skips.truncate(start);
            self.skip_gaps.insert(
                line,
                "Check PHPUnit trait skips manually because method selection is unresolved.",
            );
        } else {
            self.uncertain_skips(start);
        }
    }
}
