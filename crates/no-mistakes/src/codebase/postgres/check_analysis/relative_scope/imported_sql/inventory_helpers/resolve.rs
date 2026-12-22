use super::super::program::Shared;
use crate::codebase::postgres::embedded::walk::inventory_helpers::{
    ExecutorSlot, HelperCallee, InventoryEffect, InventoryHelper,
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
    pub out: &'a mut Vec<EmbeddedSqlCall>,
    pub unresolved: &'a mut bool,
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
        *ctx.unresolved = true;
        return;
    }
    let Some((target_path, key, helper)) = lookup_helper(shared, from, callee, ctx.options) else {
        *ctx.unresolved = true;
        return;
    };
    if !ctx.visited.insert((target_path.clone(), key, slot.clone())) {
        return;
    }
    if let Some(alias) = &helper.alias {
        walk_helper(shared, &target_path, alias, slot, depth + 1, ctx);
        return;
    }
    if helper.rest_used {
        let arg_index = match slot {
            ExecutorSlot::Positional(idx) | ExecutorSlot::OptionProperty(idx, _) => *idx,
        };
        if helper.rest_param.is_some_and(|rest| arg_index >= rest) {
            *ctx.unresolved = true;
        }
    }
    for effect in &helper.effects {
        match effect {
            InventoryEffect::DirectSql {
                origin,
                call_span,
                fallback_sql,
                ..
            } if origin.matches_direct(slot) => {
                record_direct_sql(
                    shared,
                    &target_path,
                    *call_span,
                    fallback_sql.as_deref(),
                    ctx,
                );
            }
            InventoryEffect::ForwardCall {
                origin,
                callee: next_callee,
                target_slot,
                passthrough_options,
            } if if *passthrough_options {
                origin.matches_escape(slot)
            } else {
                origin.matches_direct(slot)
            } =>
            {
                let effective_slot = match (passthrough_options, slot, target_slot) {
                    (
                        true,
                        ExecutorSlot::OptionProperty(_, prop),
                        ExecutorSlot::Positional(target_idx),
                    ) => ExecutorSlot::OptionProperty(*target_idx, prop.clone()),
                    _ => target_slot.clone(),
                };
                walk_helper(
                    shared,
                    &target_path,
                    next_callee,
                    &effective_slot,
                    depth + 1,
                    ctx,
                );
            }
            InventoryEffect::Unresolved { origin } if origin.matches_escape(slot) => {
                *ctx.unresolved = true;
            }
            _ => {}
        }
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
    let existing = shared.files.get(target_path).and_then(|file| {
        let (_, embedded) = file
            .postgres()
            .embedded_sql
            .iter()
            .find(|(profile, _)| profile == ctx.options)?;
        let index = embedded.call_spans.iter().position(|s| *s == call_span)?;
        embedded.calls.get(index)
    });
    if let Some(call) = existing {
        if call.is_unanalyzable() {
            *ctx.unresolved = true;
            return;
        }
        ctx.out.push(super::anchor_call(call, ctx.template));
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
        ctx.out.push(call);
    } else {
        *ctx.unresolved = true;
    }
}
