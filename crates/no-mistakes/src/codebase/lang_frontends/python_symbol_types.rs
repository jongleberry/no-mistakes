use std::collections::BTreeSet;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PythonSymbols {
    pub classes: Vec<PythonClass>,
    pub member_calls: Vec<PythonMemberCall>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PythonClass {
    pub name: String,
    pub bases: Vec<String>,
    pub methods: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PythonMemberCall {
    pub member: String,
    pub line: u32,
    pub owner: Option<String>,
}
