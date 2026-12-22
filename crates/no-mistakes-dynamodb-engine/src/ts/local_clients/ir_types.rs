#[derive(Clone, Debug)]
pub(super) enum InlineObjEntry {
    Spread(ClientIr),
    Prop {
        key: Option<String>,
        value: ClientIr,
    },
    Method(Option<String>),
    Getter {
        key: Option<String>,
        returns: Vec<ClientIr>,
    },
}

#[derive(Clone, Debug)]
pub(super) enum ClientIr {
    SdkClient,
    MaybeSdkClient,
    Wrapper(String),
    Ident(u32),
    ThisClass {
        class_span: u32,
        is_static: bool,
    },
    NonNull(Box<Self>),
    Await(Box<Self>),
    PromiseResolve(Box<Self>),
    CallIdent {
        callee: u32,
        optional: bool,
        args: Vec<Self>,
    },
    MethodCall {
        obj: Box<Self>,
        name: String,
        optional: bool,
    },
    Spread(Box<Self>),
    CastClient(Box<Self>, TypeHint),
    MapGet {
        map: u32,
        key_repr: Option<String>,
    },
    Member {
        obj: Box<Self>,
        key: Option<String>,
        key_repr: Option<String>,
        optional: bool,
    },
    PrivateField {
        obj: Box<Self>,
        name: String,
        optional: bool,
    },
    InlineObj(Vec<InlineObjEntry>),
    Coalesce(Box<Self>, Box<Self>),
    Cond(Box<Self>, Box<Self>),
    And(Box<Self>),
    Absence,
    Other,
}
