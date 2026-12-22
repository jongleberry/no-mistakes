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
    ObjectExpression, ObjectMethodKind, ObjectPropertyKind, Program, SimpleAssignmentTarget,
    Statement, TSAsExpression, TSInterfaceDeclaration, TSSatisfiesExpression, TSType,
    TSTypeAliasDeclaration, TSTypeAnnotation, TSTypeAssertion, UnaryExpression, UnaryOperator,
    UpdateExpression, VariableDeclaration, VariableDeclarator, WithStatement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone, Debug)]
pub(super) struct FactoryParam {
    pub(super) binding: u32,
    pub(super) type_hint: TypeHint,
    pub(super) default_val: Option<ClientIr>,
}

pub(super) struct FactoryDecl {
    pub(super) is_async: bool,
    pub(super) is_generator: bool,
    pub(super) linear_ret: Option<ClientIr>,
    pub(super) return_exprs: Vec<ClientIr>,
    pub(super) params: Vec<FactoryParam>,
    pub(super) rest_param: Option<(usize, u32, TypeHint)>,
    pub(super) return_type_hint: TypeHint,
}

pub(super) struct MapSet {
    pub(super) value: Option<ClientIr>,
    pub(super) valid_shape: bool,
}

pub(super) struct MapDecl {
    pub(super) is_const: bool,
    pub(super) init_ok: bool,
    pub(super) init_values: Vec<ClientIr>,
    pub(super) init_sources: Vec<EntriesIr>,
    pub(super) type_hint: TypeHint,
    pub(super) sets: Vec<MapSet>,
}

#[derive(Clone)]
pub(super) enum ObjInitProp {
    Spread(ClientIr),
    Method {
        key: Option<String>,
        this_safe: bool,
    },
    Getter {
        key: Option<String>,
        returns: Vec<ClientIr>,
        this_safe: bool,
    },
    Setter {
        this_safe: bool,
    },
    Data {
        key: Option<String>,
        value: ClientIr,
        this_safe_method: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ObjectWriteOp {
    Assign,
    Coalesce,
    Unsafe,
}

#[derive(Clone)]
pub(super) struct ObjectWrite {
    pub(super) prop: Option<String>,
    pub(super) value: Option<ClientIr>,
    pub(super) op: ObjectWriteOp,
}

pub(super) struct ObjectDecl {
    pub(super) is_const: bool,
    pub(super) init_props: Vec<ObjInitProp>,
    pub(super) writes: Vec<ObjectWrite>,
    pub(super) has_bad_write: bool,
}

pub(super) struct ConstInit {
    pub(super) is_const: bool,
    pub(super) alias_target: Option<u32>,
    pub(super) value: ClientIr,
}

pub(super) struct CollectedCandidates {
    pub(super) factories: FxHashMap<u32, FactoryDecl>,
    pub(super) maps: FxHashMap<u32, MapDecl>,
    pub(super) objects: FxHashMap<u32, ObjectDecl>,
    pub(super) const_inits: FxHashMap<u32, ConstInit>,
    pub(super) assigned_values: FxHashMap<u32, Vec<ClientIr>>,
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
    assigned_values: FxHashMap<u32, Vec<ClientIr>>,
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
    captured_mutated: FxHashSet<u32>,
    exported: FxHashSet<u32>,
    map_safe_ref_spans: FxHashSet<u32>,
    obj_safe_ref_spans: FxHashSet<u32>,
    ref_spans: Vec<(u32, u32)>,
    fn_stack: Vec<u32>,
    next_fn_id: u32,
    in_write_target: bool,
    has_eval_or_with: bool,
}

include!("collect_evidence.rs");
include!("collect_evidence_use.rs");
include!("collect_evidence_map.rs");
include!("collect_helpers.rs");
include!("collect_lower.rs");
include!("collect_visit.rs");
