use super::{EmbeddedSqlCall, EmbeddedSqlKind, Recovered, Template, LIMIT};
use crate::embedded::ImportedLiterals;

impl super::Input {
    fn fragment(&self, value: &str) -> Recovered {
        if let Some(condition) = &self.condition {
            return if (value == condition.key) == condition.equal {
                condition.yes.clone()
            } else {
                condition.no.clone()
            };
        }
        let mut fragment = self.base.clone();
        fragment.sql = value.to_owned();
        fragment.origins = vec![self.start; value.len()];
        fragment
    }
}

impl Template {
    pub(super) fn render(self, call: &mut EmbeddedSqlCall, imports: &ImportedLiterals) -> bool {
        let mut count = 1usize;
        let mut dimensions = std::collections::BTreeMap::new();
        let mut holes = Vec::new();
        let pieces = self.pieces;
        for mut input in self.inputs {
            if let Some(list) = &input.list {
                let Some(resolved) = list.resolve(imports) else {
                    return false;
                };
                input.count = resolved.len();
                input.values = resolved;
            }
            if input.values.iter().any(|v| {
                (input.condition.is_none() && v.is_empty())
                    || v.contains('\0')
                    || crate::embedded::helpers::sentinel::contains(v)
            }) {
                return false;
            }
            let stride = *dimensions.entry(input.id).or_insert_with(|| {
                let stride = count;
                count = count.saturating_mul(input.count);
                stride
            });
            holes.push((input, stride));
        }
        call.identifier_failure = None;
        call.identifier_members.clear();
        let plain_labels = holes.iter().any(|(h, _)| h.condition.is_none());
        call.kind = EmbeddedSqlKind::Dynamic;
        call.variants.clear();
        if count > LIMIT {
            call.identifier_failure = Some(format!(
                "identifier expansion has {count} members (limit {LIMIT})"
            ));
            call.sql_text = None;
            return true;
        }
        for index in 0..count {
            let mut sql = pieces[0].clone();
            let mut labels = Vec::new();
            for (i, (hole, stride)) in holes.iter().enumerate() {
                let member = index / stride % hole.count;
                let value = &hole.values[member];
                if !plain_labels || hole.condition.is_none() {
                    let label = format!("{} = '{value}'", hole.name);
                    if !labels.contains(&label) {
                        labels.push(label);
                    }
                }
                sql.append_sql(&hole.fragment(value));
                sql.append_sql(&pieces[i + 1]);
                sql.type_annotation |= hole.typed;
            }
            sql.closed_domain = true;
            call.variants.push(sql.publish());
            call.identifier_members.push(labels.join(", "));
        }
        true
    }
}
impl EmbeddedSqlCall {
    pub fn resolve_imports(&mut self, imports: &ImportedLiterals) {
        if let Some(template) = self.deferred_template.take() {
            template.render(self, imports);
        }
    }
}
