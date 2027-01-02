//! Resolves deferred domain columns, registers mixed-radix dimensions, and
//! enumerates compatible optional-clause choice combinations within `LIMIT`.
use super::{
    unwrap_ts_wrappers, DomainColumn, EmbeddedSqlCall, Expression, GetSpan, ImportKind, Input,
    ScopeVisitor, StrPart, LIMIT,
};
use crate::embedded::ImportedLiterals;
use std::collections::BTreeMap;

const MAX_RESOLVED_VALUE_BYTES: usize = 4096;

impl DomainColumn {
    fn resolve(&mut self, imports: &ImportedLiterals, reject_empty: bool) -> bool {
        if let Some(list) = &self.list {
            let Some(resolved) = list.resolve(imports) else {
                return false;
            };
            self.count = resolved.len();
            self.values = resolved;
        }
        if let Some(deferred) = self.deferred_values.take() {
            let Some(resolved) = deferred
                .iter()
                .map(|parts| resolve_parts(parts, imports))
                .collect::<Option<Vec<_>>>()
            else {
                return false;
            };
            self.values = resolved;
        }
        self.values
            .iter()
            .all(|v| plain_value(v) && !(reject_empty && !self.allow_empty && v.is_empty()))
    }
}

/// Whether a member can be pasted into SQL text without clashing with the
/// walk's own markers.
pub(super) fn plain_value(value: &str) -> bool {
    !value.contains('\0') && !crate::embedded::helpers::sentinel::contains(value)
}

fn resolve_parts(parts: &[StrPart], imports: &ImportedLiterals) -> Option<String> {
    let mut text = String::new();
    for part in parts {
        match part {
            StrPart::Lit(s) => text.push_str(s),
            StrPart::Import(name) => {
                let value = imports.get(name, ImportKind::Const)?.first()?;
                text.push_str(value);
            }
        }
        if text.len() > MAX_RESOLVED_VALUE_BYTES {
            return None;
        }
    }
    Some(text)
}

fn compatible(left: &[(u64, u32)], right: &[(u64, u32)]) -> bool {
    !left.iter().any(|(id, arm)| {
        right
            .iter()
            .any(|(other, branch)| id == other && arm != branch)
    })
}

type ClauseCombo = (Vec<usize>, Vec<(u64, u32)>);

pub(super) fn clause_combinations(holes: &[(Input, usize)]) -> Result<Vec<Vec<usize>>, usize> {
    let mut combos: Vec<ClauseCombo> = vec![(Vec::new(), Vec::new())];
    for (input, _) in holes {
        let Input::Clause(variants) = input else {
            continue;
        };
        let mut next = Vec::new();
        for (indices, choices) in &combos {
            for (v_idx, variant) in variants.iter().enumerate() {
                if !compatible(choices, &variant.choices) {
                    continue;
                }
                let mut merged_indices = indices.clone();
                merged_indices.push(v_idx);
                let mut merged_choices = choices.clone();
                for &choice in &variant.choices {
                    if !merged_choices.contains(&choice) {
                        merged_choices.push(choice);
                    }
                }
                next.push((merged_indices, merged_choices));
                if next.len() > LIMIT {
                    return Err(next.len());
                }
            }
        }
        combos = next;
    }
    Ok(combos.into_iter().map(|(indices, _)| indices).collect())
}

pub(super) fn resolve_holes(
    inputs: Vec<Input>,
    imports: &ImportedLiterals,
) -> Option<(Vec<(Input, usize)>, usize)> {
    let mut domain_count = 1usize;
    let mut dimensions: BTreeMap<u32, (usize, usize)> = BTreeMap::new();
    let mut holes = Vec::with_capacity(inputs.len());
    let mut selectors = BTreeMap::new();
    for mut input in inputs {
        if let Input::Join(join) = &input {
            if let Some(selector) = join.subset {
                // Choice indices are comparable only for the same imported list.
                let source = selectors
                    .entry(selector)
                    .or_insert_with(|| join.list.name.clone());
                if *source != join.list.name {
                    return None;
                }
                input = Input::Clause(join.alternatives(imports)?);
            }
        }
        let stride = match &mut input {
            Input::Domain(hole) => {
                if !hole.column.resolve(imports, true) || hole.column.count == 0 {
                    return None;
                }
                register_dimension(
                    &mut dimensions,
                    &mut domain_count,
                    hole.id,
                    hole.column.count,
                )?
            }
            Input::DomainBranch { id, columns, .. } => {
                let mut count = None;
                for column in columns.iter_mut() {
                    if !column.resolve(imports, false) || column.count == 0 {
                        return None;
                    }
                    if count.is_some_and(|prev| prev != column.count) {
                        return None;
                    }
                    count = Some(column.count);
                }
                register_dimension(&mut dimensions, &mut domain_count, *id, count?)?
            }
            Input::Clause(_) | Input::Join(_) => 0,
        };
        holes.push((input, stride));
    }
    Some((holes, domain_count))
}

fn register_dimension(
    dimensions: &mut BTreeMap<u32, (usize, usize)>,
    domain_count: &mut usize,
    id: u32,
    size: usize,
) -> Option<usize> {
    if let Some(&(stride, existing_size)) = dimensions.get(&id) {
        return (existing_size == size).then_some(stride);
    }
    let stride = *domain_count;
    *domain_count = domain_count.saturating_mul(size);
    dimensions.insert(id, (stride, size));
    Some(stride)
}

pub(super) fn record_failure(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
    call: &mut EmbeddedSqlCall,
) {
    call.note_input(expr, visitor.source);
    let target = match unwrap_ts_wrappers(expr) {
        Expression::ConditionalExpression(c) => match unwrap_ts_wrappers(&c.test) {
            Expression::BinaryExpression(b) => {
                if matches!(unwrap_ts_wrappers(&b.left), Expression::StringLiteral(_)) {
                    &b.right
                } else {
                    &b.left
                }
            }
            _ => expr,
        },
        _ => expr,
    };
    if let Some(reason) = visitor.missing_identifier(target) {
        call.identifier_failure = Some(reason);
    } else if visitor.loop_depth > 0 || matches!(target, Expression::ComputedMemberExpression(_)) {
        let span = target.span();
        let name = &visitor.source[span.start as usize..span.end as usize];
        call.identifier_failure = Some(format!("cannot prove a closed identifier set for {name}"));
    }
}
