use super::resolve::{clause_combinations, resolve_holes};
use super::{EmbeddedSqlCall, EmbeddedSqlKind, ImportKind, Input, StrPart, Template, LIMIT};
use crate::embedded::source_positions::pin_unmapped;
use crate::embedded::ImportedLiterals;

impl Template {
    pub(super) fn render(self, call: &mut EmbeddedSqlCall, imports: &ImportedLiterals) -> bool {
        let Some((holes, domain_count)) = resolve_holes(self.inputs, imports) else {
            return false;
        };
        call.identifier_failure = None;
        call.identifier_members.clear();
        call.kind = EmbeddedSqlKind::Dynamic;
        call.variants.clear();
        let combos = match clause_combinations(&holes) {
            Ok(combos) if combos.is_empty() => return false,
            Ok(combos) => combos,
            Err(_) => {
                call.identifier_failure =
                    Some(format!("identifier expansion exceeds limit {LIMIT}"));
                call.sql_text = None;
                return true;
            }
        };
        let total = domain_count.saturating_mul(combos.len());
        if total > LIMIT {
            call.identifier_failure = Some(format!(
                "identifier expansion has {total} members (limit {LIMIT})"
            ));
            call.sql_text = None;
            return true;
        }
        if holes.iter().any(|(hole, _)| !hole.has_complete_values()) {
            return false;
        }
        let plain_labels = holes
            .iter()
            .any(|(hole, _)| matches!(hole, Input::Domain(_)));
        let Some(joined) = holes
            .iter()
            .filter_map(|(hole, _)| match hole {
                Input::Join(join) => Some(join.render(imports)),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
        else {
            return false;
        };
        for domain_index in 0..domain_count {
            for clause_indices in &combos {
                let (sql, labels) = materialize(
                    &self.pieces,
                    &holes,
                    domain_index,
                    (clause_indices, &joined),
                    plain_labels,
                );
                call.variants.push(sql.publish());
                call.identifier_members.push(labels.join(", "));
            }
        }
        true
    }
}

fn materialize(
    pieces: &[super::Recovered],
    holes: &[(Input, usize)],
    domain_index: usize,
    (clause_indices, joined): (&[usize], &[super::Recovered]),
    plain_labels: bool,
) -> (super::Recovered, Vec<String>) {
    let mut sql = pieces[0].clone();
    let mut labels = Vec::new();
    let mut clause_pos = 0usize;
    let mut joined = joined.iter();
    for (i, (hole, stride)) in holes.iter().enumerate() {
        match hole {
            Input::Domain(hole) => {
                let member = domain_index / stride % hole.column.count;
                let value = &hole.column.values[member];
                push_label(&mut labels, &hole.column.name, value);
                let mut fragment = hole.base.clone();
                fragment.sql = value.to_owned();
                fragment.origins = vec![hole.start; value.len()];
                pin_unmapped(&mut fragment.positions, value, fragment.line);
                sql.append_sql(&fragment);
                sql.type_annotation |= hole.column.typed;
            }
            Input::DomainBranch {
                columns, branch, ..
            } => {
                let member = domain_index / stride % columns[0].count;
                if !plain_labels {
                    push_label(&mut labels, &columns[0].name, &columns[0].values[member]);
                }
                sql.append_sql(branch.eval(columns, member));
                sql.type_annotation |= columns.iter().any(|c| c.typed);
            }
            Input::Clause(variants) => {
                sql.append_sql(&variants[clause_indices[clause_pos]]);
                clause_pos += 1;
            }
            Input::Join(_) => {
                if let Some(text) = joined.next() {
                    sql.append_sql(text);
                }
            }
        }
        sql.append_sql(&pieces[i + 1]);
    }
    sql.closed_domain = true;
    (sql, labels)
}

fn push_label(labels: &mut Vec<String>, name: &str, value: &str) {
    let label = format!("{name} = '{value}'");
    if !labels.contains(&label) {
        labels.push(label);
    }
}

impl Input {
    fn has_complete_values(&self) -> bool {
        match self {
            Self::Domain(hole) => hole.column.values.len() >= hole.column.count,
            Self::DomainBranch { columns, .. } => columns.iter().all(|c| c.values.len() >= c.count),
            Self::Clause(_) | Self::Join(_) => true,
        }
    }
}

impl EmbeddedSqlCall {
    pub fn resolve_imports(&mut self, imports: &ImportedLiterals) {
        if let Some(template) = self.deferred_template.take() {
            template.render_arms(self, imports);
        }
    }
}

impl super::DomainColumn {
    pub(super) fn collect_requests(&self, uses: &mut Vec<(String, ImportKind)>) {
        if let Some(list) = &self.list {
            for name in list.records.iter().flat_map(|record| record.imports()) {
                uses.push((name.to_owned(), list.kind));
            }
            for (name, _) in &list.lookup_guards {
                uses.push((name.clone(), ImportKind::Lookup));
            }
            if list.records.is_empty() {
                uses.push((list.name.clone(), list.kind));
            }
        }
        if let Some(deferred) = &self.deferred_values {
            for part in deferred.iter().flatten() {
                if let StrPart::Import(name) = part {
                    uses.push((name.clone(), ImportKind::Const));
                }
            }
        }
    }
}
