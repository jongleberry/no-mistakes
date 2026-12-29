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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PythonClass {
    pub name: String,
    pub bases: Vec<String>,
    pub unknown_bases: bool,
    pub methods: BTreeSet<String>,
    pub unknown_methods: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PythonMemberCall {
    pub member: String,
    pub line: u32,
    pub owner: Option<String>,
    pub self_receiver: bool,
}
