use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[doc(hidden)]
pub struct PythonSymbols {
    pub classes: Vec<PythonClass>,
    pub member_calls: Vec<PythonMemberCall>,
    pub module_bindings: BTreeMap<String, Vec<PythonBinding>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[doc(hidden)]
pub enum PythonBinding {
    Invalid,
    Import(String),
    Class(String),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
#[doc(hidden)]
pub enum PythonTypeRef {
    Local(String),
    Module(String),
    Constructed(Box<PythonTypeRef>),
    Subscripted(Box<PythonTypeRef>),
    Object,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[doc(hidden)]
pub struct PythonClass {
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
#[doc(hidden)]
pub struct PythonMemberCall {
    pub member: String,
    pub line: u32,
    pub owner: Option<PythonTypeRef>,
    pub self_receiver: bool,
}
