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
    pub(super) flow_body: Option<Vec<super::flow_ir::FlowStmt>>,
    pub(super) return_exprs: Vec<ClientIr>,
    pub(super) params: Vec<FactoryParam>,
    pub(super) rest_param: Option<(usize, u32, TypeHint)>,
    pub(super) return_type_hint: TypeHint,
}

pub(super) struct MapSet {
    pub(super) value: Option<ClientIr>,
    pub(super) reaching: Option<(u32, ClientIr)>,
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
    pub(super) reaching: Option<(u32, ClientIr)>,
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
