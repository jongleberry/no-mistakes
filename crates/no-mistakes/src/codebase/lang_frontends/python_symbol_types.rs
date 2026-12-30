use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PythonSymbols {
    pub classes: Vec<PythonClass>,
    pub member_calls: Vec<PythonMemberCall>,
    pub module_bindings: BTreeMap<String, Vec<PythonBinding>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PythonBinding {
    Invalid,
    Import(String),
    Class(String),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum PythonTypeRef {
    Local(String),
    Module(String),
    Constructed(Box<PythonTypeRef>),
    Subscripted(Box<PythonTypeRef>),
    Object,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PythonClass {
    pub name: String,
    pub bases: Vec<PythonTypeRef>,
    pub unknown_bases: bool,
    pub explicit_metaclass: bool,
    pub methods: BTreeSet<String>,
    pub generic: bool,
    pub identity_subscript: bool,
    pub unknown_methods: BTreeSet<String>,
    pub rebound_members: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PythonMemberCall {
    pub member: String,
    pub line: u32,
    pub owner: Option<PythonTypeRef>,
    pub self_receiver: bool,
}
