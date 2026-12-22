use super::evidence::{
    extract_use_target, is_sdk_command_new, lower_entries_source, pair_value_expr,
    unwrap_expr_keep_non_null_deep, CallArgUse, ClientUseTarget, EntriesIr,
};
use super::fn_body::{collect_fn_return_exprs, fn_writes_or_escapes_this};
use super::ir::{lower_expr, ClientIr};
use super::types::{TypeHint, TypeIndex};
use super::{is_global_id, is_global_undefined, static_member_key, unwrap_keep_non_null};
use crate::ts::imports::TsDynamoImports;
use crate::ts::literals::prop_key_name;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, AssignmentExpression, AssignmentTarget, BinaryExpression,
    BinaryOperator, BindingPattern, CallExpression, Class, Declaration, ExportDefaultDeclaration,
    ExportDefaultDeclarationKind, ExportNamedDeclaration, Expression, ExpressionStatement,
    ForInStatement, ForOfStatement, FormalParameters, Function, FunctionBody, IdentifierReference,
    MethodDefinition, ObjectExpression, ObjectMethodKind, ObjectPropertyKind, Program,
    PropertyDefinition, SimpleAssignmentTarget, Statement, StaticBlock, TSAsExpression,
    TSInterfaceDeclaration, TSSatisfiesExpression, TSType, TSTypeAliasDeclaration,
    TSTypeAnnotation, TSTypeAssertion, UnaryExpression, UnaryOperator, UpdateExpression,
    VariableDeclaration, VariableDeclarator, WithStatement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;
use rustc_hash::{FxHashMap, FxHashSet};

include!("collect_types.rs");

pub(super) type AssignedValue = (ClientIr, Option<(u32, ClientIr)>);

pub(super) struct CollectedCandidates {
    pub(super) factories: FxHashMap<u32, FactoryDecl>,
    pub(super) maps: FxHashMap<u32, MapDecl>,
    pub(super) objects: FxHashMap<u32, ObjectDecl>,
    pub(super) const_inits: FxHashMap<u32, ConstInit>,
    pub(super) classes: FxHashMap<u32, ClassDecl>,
    pub(super) class_by_binding: FxHashMap<u32, u32>,
    pub(super) class_instances: FxHashMap<u32, (bool, u32)>,
    pub(super) class_ref_writes: FxHashMap<u32, Vec<(String, bool, ClassFieldWrite)>>,
    pub(super) class_ref_invalidated: FxHashSet<u32>,
    pub(super) loose_private_writes: Vec<(String, ClassFieldWrite)>,
    pub(super) assigned_values: FxHashMap<u32, Vec<AssignedValue>>,
    pub(super) assigned_factory_returns: FxHashMap<u32, Vec<ClientIr>>,
    pub(super) obj_method_calls: FxHashMap<u32, Vec<Option<String>>>,
    pub(super) typed_client_vars: FxHashMap<u32, TypeHint>,
    pub(super) typed_client_maps: FxHashMap<u32, TypeHint>,
    pub(super) typed_client_entries: FxHashMap<u32, TypeHint>,
    pub(super) typed_client_records: FxHashMap<u32, TypeHint>,
    pub(super) typed_client_arrays: FxHashMap<u32, TypeHint>,
    pub(super) local_entries: FxHashMap<u32, Vec<EntriesIr>>,
    pub(super) fn_return_entries: FxHashMap<u32, Vec<EntriesIr>>,
    pub(super) map_iter_vars: FxHashMap<u32, u32>,
    pub(super) cast_client_hints: FxHashMap<u32, TypeHint>,
    pub(super) evidenced_client_maps: FxHashSet<u32>,
    pub(super) evidenced_client_bindings: FxHashSet<u32>,
    pub(super) use_targets: Vec<(Option<TypeHint>, ClientUseTarget)>,
    pub(super) call_arg_uses: Vec<CallArgUse>,
    pub(super) decl_counts: FxHashMap<u32, u32>,
    pub(super) reassigned: FxHashSet<u32>,
    pub(super) has_unsafe_write: FxHashSet<u32>,
    pub(super) captured_mutated: FxHashSet<u32>,
    pub(super) exported: FxHashSet<u32>,
    pub(super) escaped: FxHashSet<u32>,
    pub(super) has_eval_or_with: bool,
}

pub(super) fn collect_candidates<'a>(
    program: &'a Program<'a>,
    imports: &'a TsDynamoImports,
    bindings: &'a FxHashMap<u32, u32>,
) -> CollectedCandidates {
    let mut visitor = Collector::new(program, imports, bindings);
    visitor.visit_program(program);
    let mut escaped = FxHashSet::default();
    for &(span, bid) in &visitor.ref_spans {
        let map_escaped =
            visitor.maps.contains_key(&bid) && !visitor.map_safe_ref_spans.contains(&span);
        let obj_escaped =
            visitor.objects.contains_key(&bid) && !visitor.obj_safe_ref_spans.contains(&span);
        if map_escaped || obj_escaped {
            escaped.insert(bid);
        }
    }
    visitor.finish(escaped)
}

struct Collector<'b> {
    imports: &'b TsDynamoImports,
    bindings: &'b FxHashMap<u32, u32>,
    types: TypeIndex<'b>,
    factories: FxHashMap<u32, FactoryDecl>,
    maps: FxHashMap<u32, MapDecl>,
    objects: FxHashMap<u32, ObjectDecl>,
    const_inits: FxHashMap<u32, ConstInit>,
    classes: FxHashMap<u32, ClassDecl>,
    class_by_binding: FxHashMap<u32, u32>,
    class_instances: FxHashMap<u32, (bool, u32)>,
    class_ref_writes: FxHashMap<u32, Vec<(String, bool, ClassFieldWrite)>>,
    class_ref_invalidated: FxHashSet<u32>,
    loose_private_writes: Vec<(String, ClassFieldWrite)>,
    assigned_values: FxHashMap<u32, Vec<AssignedValue>>,
    assigned_factory_returns: FxHashMap<u32, Vec<ClientIr>>,
    obj_method_calls: FxHashMap<u32, Vec<Option<String>>>,
    typed_client_vars: FxHashMap<u32, TypeHint>,
    typed_client_maps: FxHashMap<u32, TypeHint>,
    typed_client_entries: FxHashMap<u32, TypeHint>,
    typed_client_records: FxHashMap<u32, TypeHint>,
    typed_client_arrays: FxHashMap<u32, TypeHint>,
    local_entries: FxHashMap<u32, Vec<EntriesIr>>,
    fn_return_entries: FxHashMap<u32, Vec<EntriesIr>>,
    cmd_bindings: FxHashSet<u32>,
    map_iter_vars: FxHashMap<u32, u32>,
    cast_client_hints: FxHashMap<u32, TypeHint>,
    evidenced_client_maps: FxHashSet<u32>,
    evidenced_client_bindings: FxHashSet<u32>,
    use_targets: Vec<(Option<TypeHint>, ClientUseTarget)>,
    call_arg_uses: Vec<CallArgUse>,
    decl_counts: FxHashMap<u32, u32>,
    decl_fn: FxHashMap<u32, u32>,
    reassigned: FxHashSet<u32>,
    has_unsafe_write: FxHashSet<u32>,
    safe_assign_target_spans: FxHashSet<u32>,
    captured_mutated: FxHashSet<u32>,
    exported: FxHashSet<u32>,
    map_safe_ref_spans: FxHashSet<u32>,
    obj_safe_ref_spans: FxHashSet<u32>,
    ref_spans: Vec<(u32, u32)>,
    fn_stack: Vec<u32>,
    class_ctx_stack: Vec<(u32, bool)>,
    local_assign_ir: Vec<FxHashMap<u32, ClientIr>>,
    next_fn_id: u32,
    in_write_target: bool,
    has_eval_or_with: bool,
}

include!("collect_class.rs");
include!("collect_private.rs");
include!("collect_evidence.rs");
include!("collect_evidence_use.rs");
include!("collect_evidence_map.rs");
include!("collect_helpers.rs");
include!("collect_lower.rs");
include!("collect_visit.rs");
