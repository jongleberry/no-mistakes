use super::ir::{collect_expr_mentions, collect_stmt_mentions, lower_expr, ClientIr, MentionSet};
use super::{
    is_global_id, is_global_undefined, is_safe_assign_op, static_member_key, unwrap_keep_non_null,
};
use crate::ts::imports::TsDynamoImports;
use crate::ts::literals::prop_key_name;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, AssignmentExpression, AssignmentTarget, BinaryExpression,
    BinaryOperator, BindingPattern, CallExpression, Declaration, ExportDefaultDeclaration,
    ExportDefaultDeclarationKind, ExportNamedDeclaration, Expression, ExpressionStatement,
    ForInStatement, ForOfStatement, Function, FunctionBody, IdentifierReference, ObjectExpression,
    ObjectPropertyKind, Program, SimpleAssignmentTarget, Statement, TSType, UnaryExpression,
    UnaryOperator, UpdateExpression, VariableDeclaration, VariableDeclarator, WithStatement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;
use rustc_hash::{FxHashMap, FxHashSet};

pub(super) struct FactoryDecl {
    pub(super) is_async: bool,
    pub(super) is_generator: bool,
    pub(super) linear_ret: Option<ClientIr>,
    pub(super) mentions: MentionSet,
}

pub(super) struct MapSet {
    pub(super) value: Option<ClientIr>,
    pub(super) valid_shape: bool,
    pub(super) mentions: MentionSet,
}

pub(super) struct MapDecl {
    pub(super) is_const: bool,
    pub(super) init_ok: bool,
    pub(super) init_values: Vec<ClientIr>,
    pub(super) init_mentions: MentionSet,
    pub(super) sets: Vec<MapSet>,
}

pub(super) enum ObjInitProp {
    Spread(MentionSet),
    Method(Option<String>),
    Data {
        key: Option<String>,
        value: ClientIr,
        mentions: MentionSet,
    },
}

pub(super) struct ObjectWrite {
    pub(super) prop: Option<String>,
    pub(super) value: Option<ClientIr>,
    pub(super) mentions: MentionSet,
    pub(super) safe_op: bool,
    pub(super) is_delete: bool,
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
    pub(super) mentions: MentionSet,
}

pub(super) struct CollectedCandidates {
    pub(super) factories: FxHashMap<u32, FactoryDecl>,
    pub(super) maps: FxHashMap<u32, MapDecl>,
    pub(super) objects: FxHashMap<u32, ObjectDecl>,
    pub(super) const_inits: FxHashMap<u32, ConstInit>,
    pub(super) decl_counts: FxHashMap<u32, u32>,
    pub(super) reassigned: FxHashSet<u32>,
    pub(super) captured_mutated: FxHashSet<u32>,
    pub(super) exported: FxHashSet<u32>,
    pub(super) escaped: FxHashSet<u32>,
    pub(super) has_eval_or_with: bool,
}

pub(super) fn collect_candidates(
    program: &Program<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
) -> CollectedCandidates {
    let mut visitor = Collector {
        imports,
        bindings,
        factories: FxHashMap::default(),
        maps: FxHashMap::default(),
        objects: FxHashMap::default(),
        const_inits: FxHashMap::default(),
        decl_counts: FxHashMap::default(),
        decl_fn: FxHashMap::default(),
        reassigned: FxHashSet::default(),
        captured_mutated: FxHashSet::default(),
        exported: FxHashSet::default(),
        map_safe_ref_spans: FxHashSet::default(),
        obj_safe_ref_spans: FxHashSet::default(),
        ref_spans: Vec::new(),
        fn_stack: vec![0],
        next_fn_id: 1,
        in_write_target: false,
        has_eval_or_with: false,
    };
    visitor.visit_program(program);
    let mut escaped = FxHashSet::default();
    for (span, bid) in visitor.ref_spans {
        let map_escaped =
            visitor.maps.contains_key(&bid) && !visitor.map_safe_ref_spans.contains(&span);
        let obj_escaped =
            visitor.objects.contains_key(&bid) && !visitor.obj_safe_ref_spans.contains(&span);
        if map_escaped || obj_escaped {
            escaped.insert(bid);
        }
    }
    CollectedCandidates {
        factories: visitor.factories,
        maps: visitor.maps,
        objects: visitor.objects,
        const_inits: visitor.const_inits,
        decl_counts: visitor.decl_counts,
        reassigned: visitor.reassigned,
        captured_mutated: visitor.captured_mutated,
        exported: visitor.exported,
        escaped,
        has_eval_or_with: visitor.has_eval_or_with,
    }
}

struct Collector<'b> {
    imports: &'b TsDynamoImports,
    bindings: &'b FxHashMap<u32, u32>,
    factories: FxHashMap<u32, FactoryDecl>,
    maps: FxHashMap<u32, MapDecl>,
    objects: FxHashMap<u32, ObjectDecl>,
    const_inits: FxHashMap<u32, ConstInit>,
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

include!("collect_helpers.rs");
include!("collect_lower.rs");
include!("collect_visit.rs");
