use super::{bare, owner, qualifier, Inputs, SqlTransformedColumnUseFact};
use sqlparser::ast::{Expr, Spanned};

impl Inputs<'_, '_, '_> {
    // Keep a fact for catalog validation even though this value is fixed per inner scan.
    pub(super) fn outer_bound(&mut self, expr: &Expr) {
        let at = expr.span().start;
        let provenance = Provenance::new(expr, self.outer, self.positions, self.bounds);
        self.transformed(
            expr,
            (
                "outer-bound",
                (at.line as usize, at.column as usize),
                &provenance,
            ),
        );
    }

    pub(super) fn transformed(
        &mut self,
        expr: &Expr,
        (transformation, expression_site, provenance): (&str, (usize, usize), &Provenance),
    ) {
        let Some((_, column)) = bare(expr, self.positions) else {
            return;
        };
        let qualifier = qualifier(expr);
        let driving_probe = self
            .probe_value
            .filter(|_| {
                self.probed.is_none()
                    || (qualifier.is_some()
                        && owner(self.probed.unwrap(), qualifier.as_deref())
                            .0
                            .is_empty()
                        && !owner(self.relations, qualifier.as_deref()).0.is_empty())
            })
            .map(|index| &self.probes[index]);
        let scope = if transformation == "outer-bound" {
            self.outer
        } else {
            self.relations
        };
        let (table, candidate_tables) = owner(scope, qualifier.as_deref());
        self.out.push(SqlTransformedColumnUseFact {
            table,
            column,
            candidate_tables,
            clause: self.clause,
            line: expr.span().start.line.max(1) as usize,
            column_position: expr.span().start.column.max(1) as usize,
            transformation: transformation.into(),
            bare_anchors: super::super::anchors::for_column(
                self.anchors,
                self.relations,
                expr,
                false,
            ),
            driving_probe: driving_probe.map(|probe| probe.key.clone()),
            driving_probe_reads_target: driving_probe.is_some_and(|probe| probe.reads_target),
            driving_probe_anchored: driving_probe.is_some_and(|probe| probe.anchored),
            comparison_peer: None,
            expression: provenance.expression.clone(),
            outer_join_residual: false,
            index_operand: provenance.index_operand,
            expression_relations: provenance.references.clone(),
            expression_single_relation: provenance.single_relation,
            expression_site,
        });
    }
}

fn references(
    expression: &Expr,
    relations: &[crate::statements::select::uses::scope::BaseRel],
    positions: crate::statements::value::PlaceholderPositions<'_>,
) -> (Vec<crate::statements::SqlTransformedColumnProbeFact>, bool) {
    let mut references = Vec::new();
    let mut occurrences = std::collections::BTreeSet::new();
    let _: std::ops::ControlFlow<()> =
        crate::erased_visit_fn::visit_expressions(expression, |expr| {
            if let Some((_, column)) = bare(expr, positions) {
                let qualifier = qualifier(expr);
                let (table, candidate_tables) = owner(relations, qualifier.as_deref());
                if let Some(qualifier) = qualifier {
                    let occurrence = relations.iter().find(|relation| {
                        relation.alias.as_deref() == Some(&qualifier)
                            || (relation.alias.is_none() && relation.table == table)
                    });
                    occurrences.insert(
                        occurrence
                            .map(|relation| relation.alias.as_deref().unwrap_or(&relation.table))
                            .unwrap_or(&qualifier)
                            .to_string(),
                    );
                }

                references.push(crate::statements::SqlTransformedColumnProbeFact {
                    table,
                    column,
                    candidate_tables,
                });
            }
            std::ops::ControlFlow::Continue(())
        });
    (references, occurrences.len() <= 1)
}

pub(super) struct Provenance {
    expression: std::sync::Arc<Expr>,
    references: std::sync::Arc<Vec<crate::statements::SqlTransformedColumnProbeFact>>,
    single_relation: bool,
    index_operand: bool,
}
impl Provenance {
    pub(super) fn new(
        expression: &Expr,
        relations: &[crate::statements::select::uses::scope::BaseRel],
        positions: crate::statements::value::PlaceholderPositions<'_>,
        bounds: &super::index_operands::Bounds,
    ) -> Self {
        let (references, single_relation) = references(expression, relations, positions);
        Self {
            expression: std::sync::Arc::new(expression.clone()),
            references: std::sync::Arc::new(references),
            single_relation,
            index_operand: bounds.is_operand(expression),
        }
    }
}
