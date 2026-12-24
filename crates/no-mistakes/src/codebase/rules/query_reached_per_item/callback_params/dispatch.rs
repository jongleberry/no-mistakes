//! The members a computed call can pick from, judged like passed callbacks.
use super::resolve::{resolve_arg, ResolveContext};
use super::resolve_member::{has_receiver_mutation, resolve_exported_value, static_import_file};
use super::value_proof::CallbackValue;
use super::{local_callable_node, usable_ts, ArgOutcome, CallbackSinks, PerItemParamIndex};
use super::super::{CheckFactMap, DepGraph, NodeId};
use crate::codebase::dependencies::extract::{
    DispatchMember, DynamicDispatch, ImportedBindingKind,
};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::config::v2::schema::EffectKindConfig;
use std::path::{Path, PathBuf};

/// A table whose every member is visible in one `const` literal.
pub(in super::super) struct Table<'a> {
    file: PathBuf,
    ts: &'a TsFileFacts,
    members: &'a [DispatchMember],
}

impl PerItemParamIndex {
    /// `None` when the table cannot be read, or something can change it.
    pub(in super::super) fn dispatch_table<'a>(
        &self,
        graph: &DepGraph,
        facts: &'a CheckFactMap,
        file: &Path,
        call: &DynamicDispatch,
    ) -> Option<Table<'a>> {
        let name = call.table.as_deref()?;
        let ts = usable_ts(facts, file)?;
        if has_receiver_mutation(ts, name, Some(call.scope)) {
            return None;
        }
        let local = ts
            .dispatch
            .tables
            .iter()
            .find(|table| table.name == name && table.scope == call.scope);
        let (def_file, def_ts, table) = match local {
            Some(table) => (file.to_path_buf(), ts, table),
            None if call.scope == 0 => {
                let import = ts.imported_bindings.iter().find(|import| {
                    import.local == name
                        && !import.is_type_only
                        && import.kind != ImportedBindingKind::Namespace
                })?;
                let export = match import.kind {
                    ImportedBindingKind::Default => "default",
                    _ => import.imported.as_str(),
                };
                let target = static_import_file(graph, file, &import.specifier)?;
                let (def_file, local) = resolve_exported_value(graph, facts, target, export, 0)?;
                let def_ts = usable_ts(facts, &def_file)?;
                if has_receiver_mutation(def_ts, &local, Some(0)) {
                    return None;
                }
                let table = def_ts
                    .dispatch
                    .tables
                    .iter()
                    .find(|table| table.name == local && table.scope == 0)?;
                (def_file, def_ts, table)
            }
            None => return None,
        };
        let exported = (def_file.clone(), table.name.clone());
        if self.mutated_exported_objects.contains(&exported) {
            return None;
        }
        Some(Table {
            file: def_file,
            ts: def_ts,
            members: table.members.as_deref()?,
        })
    }

    /// What any member can reach. `unresolved` says that one cannot be judged.
    pub(in super::super) fn judge_table(
        &self,
        graph: &DepGraph,
        facts: &CheckFactMap,
        table: &Table<'_>,
        sinks: CallbackSinks<'_>,
        effect: &EffectKindConfig,
        excluded: &[NodeId],
    ) -> ArgOutcome {
        let ctx = ResolveContext {
            graph,
            facts,
            calls: self,
            entry: &table.file,
            ts: table.ts,
            file: &table.file,
            sinks,
            effect,
            excluded,
            mutated_exported_objects: &self.mutated_exported_objects,
            depth: 0,
            await_result: false,
        };
        let mut all = ArgOutcome::default();
        for member in table.members {
            match member {
                DispatchMember::Function(id) => {
                    match local_callable_node(table.ts, &table.file, *id) {
                        Some(node) => all.push_node(excluded, node),
                        None => all.unresolved = true,
                    }
                }
                DispatchMember::Reference(value) => {
                    let mut one = ArgOutcome::default();
                    let kind = resolve_arg(&ctx, value, &mut one);
                    if !one.has_targets() && (one.unresolved || kind == CallbackValue::UNKNOWN) {
                        all.unresolved = true;
                    }
                    if let Some((name, transaction)) = one.direct_sink {
                        all.merge_direct(&name, transaction);
                    }
                    all.arg_nodes.append(&mut one.arg_nodes);
                }
                DispatchMember::Inert => {}
            }
        }
        all
    }
}
