mod batch_call;
pub(crate) mod batch_expr;
mod batch_return;
mod batch_switch;
mod batch_try;
mod bounds;
mod branch_flow;
mod cleanup;
mod client_scope;
mod command_input;
mod command_join;
mod const_join;
mod const_scope;
mod control_flow;
pub(crate) mod delay;
mod exit_frames;
mod expr;
mod factories;
mod file;
mod flow;
pub use factories::{has_ts_dynamodb_hint, PreparedDynamoFile, ProviderLookup};
pub(crate) use flow::{CursorCatch, CursorSwitch};
mod imports;
mod literals;
mod local_clients;
mod loop_carry;
mod member_mut;
mod metadata;
mod object_literal;
mod operations;
mod retry_paths;
mod scalar_fields;
mod scope;
mod send;
mod top_consts;
mod try_flow;
mod value_writes;
mod visit;
mod visit_calls;
mod wrapper_calls;
use crate::facts::{DynamoFileFacts, DynamoLanguage, DynamoOpKind};
pub use file::{extract_ts_file_facts, extract_ts_program_facts};
use imports::TsDynamoImports;
use literals::{ConstBindings, StaticExpr};
use local_clients::LocalClientIndex;
use oxc_ast::ast::{Expression, Program};
use oxc_ast_visit::Visit;
use rustc_hash::FxHashMap;
use send::is_client_init;
use top_consts::collect_top_consts;
use visit::TsCollector;

/// Reuse the request's value binding offsets across wrapper configurations.
pub fn extract_ts_program_facts_with_bindings(
    rel_path: &str,
    program: &Program<'_>,
    source: &str,
    custom_wrappers: &[String],
    bindings: std::sync::Arc<FxHashMap<u32, u32>>,
) -> PreparedDynamoFile {
    let imports = TsDynamoImports::collect(program, custom_wrappers, &bindings);
    let local_clients =
        LocalClientIndex::collect(program, &imports, std::sync::Arc::clone(&bindings));
    let mut consts = ConstBindings::default();
    let mut top_clients = FxHashMap::default();
    collect_top_consts(
        program,
        &mut consts,
        &imports,
        &local_clients,
        &mut top_clients,
    );
    let mut collector = TsCollector {
        rel_path,
        source,
        imports,
        local_clients,
        consts,
        const_shadow_scopes: Vec::new(),
        in_for_left: false,
        in_var_decl: false,
        fn_scope_depths: vec![(0, 0, 0)],
        command_var_scopes: vec![FxHashMap::default()],
        client_var_scopes: vec![top_clients],
        local_paginator_scopes: vec![FxHashMap::default()],
        loop_depth: 0,
        flow: index(program, delay::Timers::collect(program, bindings)),
        for_await_paginator: false,
        direct_return_call_start: None,
        immediate_callee_start: None,
        reachable: true,
        return_exit_frames: Vec::new(),
        throw_exit_frames: Vec::new(),
        break_exit_frames: Vec::new(),
        finalizer_jump_gates: Vec::new(),
        pending_label: None,
        scope_stack: Vec::new(),
        wrapper_ops: FxHashMap::default(),
        current_fn: None,
        judged: Default::default(),
        current_class: None,
        operations: operations::Operations::default(),
        factory_pairs: Vec::new(),
        unresolved_send_lines: Vec::new(),
    };
    collector.visit_program(program);
    collector.pop_paginator_scope();
    PreparedDynamoFile {
        exports: factories::exports(program, &collector),
        pairs: collector.factory_pairs,
        facts: DynamoFileFacts {
            file: rel_path.to_owned(),
            language: DynamoLanguage::TypeScript,
            operations: collector.operations.facts,
            unresolved_send_lines: collector.unresolved_send_lines,
            parse_error: None,
        },
    }
}

pub(super) fn member_callee_path(expr: &Expression<'_>) -> Option<String> {
    match expr {
        Expression::Identifier(id) => Some(id.name.as_str().to_owned()),
        Expression::StaticMemberExpression(m) => {
            let prefix = member_callee_path(&m.object)?;
            Some(format!("{prefix}.{}", m.property.name.as_str()))
        }
        _ => None,
    }
}

pub(super) type LocalPaginatorEntry = (DynamoOpKind, oxc_span::Span, Option<StaticExpr>);

fn index(program: &Program<'_>, timers: delay::Timers) -> crate::flow_index::FlowIndex {
    let mut flow = crate::flow_index::FlowIndex::default();
    flow.timers = timers;
    flow.push();
    flow.declare_program_vars(program);
    flow.visit_program(program);
    flow.record_pending_cursor_loss();
    flow
}
