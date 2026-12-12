use super::super::anchors::{has_join_equality, reads_probe_row};
use super::{bare, owner, qualifier, Expr, Inputs, Probe};

pub(super) struct DrivingProbe {
    pub(super) key: Probe,
    pub(super) reads_target: bool,
    pub(super) anchored: bool,
}

impl Inputs<'_, '_, '_> {
    pub(super) fn equality_operand(&mut self, operand: &Expr, other: &Expr) {
        let previous = (self.probe_value, self.positive_conjunct);
        self.positive_conjunct = false;
        self.probe_value = bare(other, self.positions).and_then(|(_, column)| {
            let qualifier = qualifier(other);
            let scope = self.probed.unwrap_or(self.relations);
            let (table, candidate_tables) = owner(scope, qualifier.as_deref());
            (self.probed.is_none()
                || (qualifier.is_some()
                    && !table.is_empty()
                    && owner(self.relations, qualifier.as_deref()).0 == table))
                .then(|| {
                    let reads_target =
                        reads_probe_row(operand, other, self.relations, self.positions);
                    let anchored = reads_target
                        && self.probed.is_some()
                        && has_join_equality(self.anchors, self.relations, other, &column);
                    self.probes.push(DrivingProbe {
                        key: Probe {
                            table,
                            column,
                            candidate_tables,
                        },
                        reads_target,
                        anchored,
                    });
                    self.probes.len() - 1
                })
        });
        self.walk(operand, None);
        (self.probe_value, self.positive_conjunct) = previous;
    }
}
