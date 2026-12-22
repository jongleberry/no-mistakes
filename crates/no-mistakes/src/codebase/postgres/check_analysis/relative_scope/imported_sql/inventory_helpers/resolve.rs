use super::super::program::Shared;
use crate::codebase::postgres::embedded::walk::inventory_helpers::{
    EffectResolution, ExecutorSlot, HelperCallee, InventoryEffect, InventoryHelper,
    InventoryHelperCall,
};
use crate::codebase::postgres::{EmbeddedSqlCall, EmbeddedSqlKind, EmbeddedSqlOptions};
use crate::fx::FxHashSet;
use std::path::{Path, PathBuf};

const MAX_DEPTH: usize = 32;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum HelperKey {
    Top(String),
    Scoped(u32),
}

pub(super) struct ResolveCtx<'a> {
    pub options: &'a EmbeddedSqlOptions,
    pub template: &'a EmbeddedSqlCall,
    pub visited: &'a mut FxHashSet<(PathBuf, HelperKey, ExecutorSlot)>,
    pub seen_sql: &'a mut FxHashSet<(PathBuf, (u32, u32))>,
    pub out: &'a mut Vec<InventoryHelperCall>,
    pub route: &'a mut super::GapPath,
    pub gaps: &'a mut Vec<super::GapPath>,
}

pub(super) fn walk_helper(
    shared: &mut Shared<'_, impl FnMut(&str, &Path) -> Option<PathBuf>>,
    from: &Path,
    callee: &HelperCallee,
    slot: &ExecutorSlot,
    depth: usize,
    ctx: &mut ResolveCtx<'_>,
) {
    if depth >= MAX_DEPTH {
        ctx.gaps.push(ctx.route.clone());
        return;
    }
    let Some((target_path, key, helper)) = lookup_helper(shared, from, callee, ctx.options) else {
        ctx.gaps.push(ctx.route.clone());
        return;
    };
    if !ctx.visited.insert((target_path.clone(), key, slot.clone())) {
        return;
    }
    if let Some(alias) = &helper.alias {
        walk_helper(shared, &target_path, alias, slot, depth + 1, ctx);
        return;
    }
    if helper
        .rest_param
        .is_some_and(|rest| slot.arg_index() >= rest)
    {
        for span in helper.rest_uses {
            ctx.route.push((target_path.clone(), span));
            ctx.gaps.push(ctx.route.clone());
            ctx.route.pop();
        }
    }
    for effect in &helper.effects {
        // Passing the whole options object to an executor is not invoking it.
        // Reuse the recorded query or gap before attempting helper resolution.
        let recorded = matches!(effect, InventoryEffect::ForwardCall { call_span, .. }
            if helper_query(shared, &target_path, ctx.options, *call_span)
                .is_some_and(|call| !call.lock_helper_origin));
        let resolution = effect.resolve_for_slot(slot, recorded);
        let span = match effect {
            InventoryEffect::ForwardCall { call_span, .. }
            | InventoryEffect::DirectSql { call_span, .. }
            | InventoryEffect::Unresolved { call_span, .. } => *call_span,
        };
        ctx.route.push((target_path.clone(), span));
        match resolution {
            EffectResolution::Unrelated => {}
            EffectResolution::DirectSql {
                call_span,
                fallback_sql,
            } => record_direct_sql(shared, &target_path, call_span, fallback_sql, ctx),
            EffectResolution::ForwardCall {
                callee: next_callee,
                target_slot,
            } => walk_helper(
                shared,
                &target_path,
                next_callee,
                &target_slot,
                depth + 1,
                ctx,
            ),
            EffectResolution::Unresolved => ctx.gaps.push(ctx.route.clone()),
        }
        ctx.route.pop();
    }
}

fn lookup_helper(
    shared: &mut Shared<'_, impl FnMut(&str, &Path) -> Option<PathBuf>>,
    from: &Path,
    callee: &HelperCallee,
    options: &EmbeddedSqlOptions,
) -> Option<(PathBuf, HelperKey, InventoryHelper)> {
    let (target_path, key) = match callee {
        HelperCallee::LocalFn(start) => (from.to_path_buf(), HelperKey::Scoped(*start)),
        HelperCallee::Name(name) => {
            let (origin, local) = shared.find(from, name, None)?;
            (origin, HelperKey::Top(local))
        }
        HelperCallee::Member(ns, prop) => {
            let (origin, local) = shared.find(from, ns, Some(prop))?;
            (origin, HelperKey::Top(local))
        }
    };
    let file = shared.files.get(&target_path)?;
    if file.ts.parse_error.is_some() || file.ts.operational_error.is_some() {
        return None;
    }
    let (_, embedded) = file
        .postgres()
        .embedded_sql
        .iter()
        .find(|(profile, _)| profile == options)?;
    let helper = match &key {
        HelperKey::Top(name) => embedded.inventory_helpers.top_level.get(name)?,
        HelperKey::Scoped(start) => embedded.inventory_helpers.scoped.get(start)?,
    };
    Some((target_path, key, helper.clone()))
}

fn helper_query<'a>(
    shared: &'a Shared<'_, impl FnMut(&str, &Path) -> Option<PathBuf>>,
    target_path: &Path,
    options: &EmbeddedSqlOptions,
    span: (u32, u32),
) -> Option<&'a EmbeddedSqlCall> {
    let (_, embedded) = shared
        .files
        .get(target_path)?
        .postgres()
        .embedded_sql
        .iter()
        .find(|(profile, _)| profile == options)?;
    super::recorded_call(embedded, span)
}

fn record_direct_sql(
    shared: &Shared<'_, impl FnMut(&str, &Path) -> Option<PathBuf>>,
    target_path: &Path,
    call_span: (u32, u32),
    fallback_sql: Option<&str>,
    ctx: &mut ResolveCtx<'_>,
) {
    if !ctx.seen_sql.insert((target_path.to_path_buf(), call_span)) {
        return;
    }
    let existing = helper_query(shared, target_path, ctx.options, call_span);
    if let Some(call) = existing {
        if call.is_unanalyzable() && call.variants.is_empty() {
            ctx.gaps.push(ctx.route.clone());
            return;
        }
        ctx.out.push(InventoryHelperCall {
            call: super::anchor_call(call, ctx.template),
            origin_file: Some(target_path.to_path_buf()),
        });
        return;
    }
    if let Some(sql) = fallback_sql {
        let mut call = ctx.template.clone();
        call.sql_text = Some(sql.to_owned());
        call.kind = EmbeddedSqlKind::Inline;
        call.variants.clear();
        call.declaration_line = None;
        call.sql_source_positions.clear();
        call.sql_source_offsets = Default::default();
        ctx.out.push(InventoryHelperCall {
            call,
            origin_file: None,
        });
    } else {
        ctx.gaps.push(ctx.route.clone());
    }
}
