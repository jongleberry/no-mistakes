mod assumed;
mod fill;
mod poisoned;
mod publish;
mod replaced;
use super::unpublish::{unpublish, unpublish_origins};
use crate::embedded::placeholders::publish_placeholders_with_positions;
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use crate::embedded::walk::resolve::rewrite_origins;
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlKind, EmbeddedSqlVariant};
use crate::fx::FxHashMap;
pub use assumed::assumes_a_value;
use fill::fill_all;
use publish::variant as publish_variant;
pub use replaced::Replaced;

/// Every alternative text of each hole, by the site index the walk gave it.
type Holes = FxHashMap<usize, Vec<RecoveredSql>>;

/// Fills every hole of `template` and republishes it. A call whose own text
/// holds holes becomes a complete `Composed` call when every hole has one
/// text, and a call with finite alternatives otherwise; a call whose holes
/// sit in its complete alternatives keeps its kind and legacy text and gets
/// filled alternatives. Any gap, or more than `budget` results, yields `None`
/// so the dynamic call stays in place. `groups` zips holes that share one
/// choice. Frozen object records pass a higher budget; other calls stay at
/// the default variant cap.
pub fn splice_grouped(
    template: &EmbeddedSqlCall,
    holes: &Holes,
    replaced: &Replaced,
    groups: &FxHashMap<usize, u32>,
    budget: usize,
) -> Option<EmbeddedSqlCall> {
    if !template.variants.is_empty() {
        let mut variants = Vec::new();
        for variant in &template.variants {
            for filled in splice_variant(variant, holes, replaced, groups, budget)? {
                EmbeddedSqlVariant::push_unique(&mut variants, filled);
            }
        }
        if crate::embedded::forms_limit::over(variants.len(), budget) {
            return None;
        }
        let mut call = EmbeddedSqlCall {
            variants,
            ..template.clone()
        };
        // Finalization removes the raw mirror of a complete singleton so only
        // its provenance-bearing variant is spliced. Rebuild that public mirror
        // from the filled result, never from the marker-bearing template.
        if template.kind != EmbeddedSqlKind::Dynamic
            && template.variants.len() == 1
            && !template.variants_truncated()
        {
            if call.variants.len() == 1 && !call.variants_truncated() {
                let filled = &call.variants[0];
                call.sql_text = Some(filled.sql_text.clone());
                call.kind = EmbeddedSqlKind::Composed;
                call.declaration_line = Some(filled.line);
                call.sql_source_positions = filled.sql_source_positions.clone();
                call.recovered_placeholder_positions =
                    filled.recovered_placeholder_positions.clone();
                call.poisoned_member_position = filled.poisoned_member_position;
            } else {
                call.sql_text = None;
                call.kind = EmbeddedSqlKind::Dynamic;
                call.declaration_line = None;
                call.sql_source_positions.clear();
                call.recovered_placeholder_positions.clear();
                call.poisoned_member_position = None;
            }
        }
        return Some(call);
    }
    let published = template.sql_text.as_deref()?;
    let first_line = match template.kind {
        EmbeddedSqlKind::Inline => template.line,
        _ => template.declaration_line.unwrap_or(template.line),
    };
    let sql = unpublish(published, &template.recovered_placeholder_positions)?;
    let caller = RecoveredSql {
        invocations: Default::default(),
        origins: if template.sql_source_offsets.is_empty() {
            vec![0; sql.len()]
        } else {
            unpublish_origins(
                published,
                &template.recovered_placeholder_positions,
                &template.sql_source_offsets,
            )?
        },
        positions: template.sql_source_positions.clone(),
        line: first_line,
        sql,
    };
    let poisoned = poisoned::internal_offset(
        published,
        &template.recovered_placeholder_positions,
        template.poisoned_member_position,
    );
    let mut filled = fill_all(&caller, holes, replaced, poisoned, groups, budget)?;
    if filled.len() > 1 {
        let mut variants = Vec::new();
        for (joined, poisoned) in filled {
            let mut variant = publish_variant(joined, Vec::new());
            variant.poisoned_member = template.poisoned_member;
            variant.poisoned_member_position =
                poisoned.and_then(|at| poisoned::coordinate_at(&variant.sql_text, at));
            EmbeddedSqlVariant::push_unique(&mut variants, variant);
        }
        return Some(EmbeddedSqlCall {
            variants,
            sql_text: None,
            kind: EmbeddedSqlKind::Dynamic,
            declaration_line: None,
            sql_source_positions: Vec::new(),
            recovered_placeholder_positions: Vec::new(),
            poisoned_member_position: None,
            ..template.clone()
        });
    }
    let (joined, poisoned) = filled.pop()?;
    let sql_source_offsets = rewrite_origins(&joined.sql, &joined.origins, 0, true);
    let (sql_text, recovered_placeholder_positions) =
        publish_placeholders_with_positions(joined.sql);
    let poisoned_member_position = poisoned.and_then(|at| poisoned::coordinate_at(&sql_text, at));
    Some(EmbeddedSqlCall {
        sql_text: Some(sql_text),
        kind: EmbeddedSqlKind::Composed,
        declaration_line: Some(joined.line),
        sql_source_positions: joined.positions,
        sql_source_offsets: sql_source_offsets.into(),
        recovered_placeholder_positions,
        poisoned_member_position,
        ..template.clone()
    })
}

fn splice_variant(
    variant: &EmbeddedSqlVariant,
    holes: &Holes,
    replaced: &Replaced,
    groups: &FxHashMap<usize, u32>,
    budget: usize,
) -> Option<Vec<EmbeddedSqlVariant>> {
    let positions = &variant.recovered_placeholder_positions;
    let sql = unpublish(&variant.sql_text, positions)?;
    let origins = if variant.sql_source_offsets.is_empty() {
        vec![0; sql.len()]
    } else {
        unpublish_origins(&variant.sql_text, positions, &variant.sql_source_offsets)?
    };
    let caller = RecoveredSql {
        invocations: super::unpublish::unpublish_invocations(
            &variant.sql_text,
            &variant.recovered_placeholder_positions,
            variant.invocations.clone(),
        )?,
        sql,
        origins,
        line: variant.line,
        positions: variant.sql_source_positions.clone(),
    };
    let poisoned = poisoned::internal_offset(
        &variant.sql_text,
        positions,
        variant.poisoned_member_position,
    );
    Some(
        fill::fill_with_boundaries(
            &caller,
            holes,
            replaced,
            [fill::internal_boundary(variant), poisoned],
            groups,
            budget,
        )?
        .into_iter()
        .map(|(joined, [boundary, poisoned])| {
            let mut filled = publish_variant(joined, variant.append_sites.clone());
            filled.variants_truncated = variant.variants_truncated;
            filled.poisoned_member = variant.poisoned_member;
            filled.poisoned_member_position =
                poisoned.and_then(|at| poisoned::coordinate_at(&filled.sql_text, at));
            filled.closed_domain = variant.closed_domain;
            filled.type_annotation = variant.type_annotation;
            filled.first_append_offset = boundary;
            filled
        })
        .collect(),
    )
}
