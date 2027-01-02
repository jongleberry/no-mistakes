use std::collections::BTreeSet;

#[derive(Debug, Clone, Default)]
pub(crate) struct AttributeFacts {
    pub possible_bases: BTreeSet<String>,
    /// Each class with a base list, with the bases it names.
    pub class_bases: Vec<(String, Vec<AttributeUsage>)>,
    pub globals: Vec<Import>,
    pub local: Vec<(std::ops::Range<usize>, Import)>,
    pub non_methods: Vec<AttributeUsage>,
    pub methods: Vec<AttributeUsage>,
}

#[derive(Debug, Clone)]
pub(crate) struct Import {
    pub conditions: Vec<(String, bool)>,
    pub speculative: bool,
    pub alias: Option<String>,
    pub target: String,
}

#[derive(Debug, Clone)]
pub(crate) struct AttributeUsage {
    pub owner: Option<String>,
    pub offset: usize,
    pub name: String,
    pub verbatim: bool,
}
