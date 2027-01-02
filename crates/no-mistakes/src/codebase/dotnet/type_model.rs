use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CSharpTypeDeclaration {
    pub name: String,
    pub namespace: String,
    pub nesting: Vec<String>,
    pub arity: usize,
    pub identity: String,
    pub start: usize,
    pub end: usize,
}

impl CSharpTypeDeclaration {
    pub(crate) fn qualified_path(&self) -> String {
        let mut parts = Vec::new();
        if !self.namespace.is_empty() {
            parts.push(self.namespace.as_str());
        }
        parts.extend(self.nesting.iter().map(String::as_str));
        parts.push(self.name.as_str());
        parts.join(".")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CSharpMemberType {
    pub owner: String,
    pub name: String,
    pub type_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct DotnetReceiverRef {
    pub member: String,
    pub receiver: DotnetReceiver,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum DotnetReceiver {
    Chain {
        root: String,
        path: Vec<String>,
    },
    Member {
        owner: Option<usize>,
        member: String,
        alias: Option<String>,
        path: Vec<String>,
    },
    Factory {
        owner: String,
        method: String,
        awaited: bool,
        arguments: Vec<String>,
    },
    Unknown,
}

pub(crate) type TypeDeclarationIndex = Vec<(PathBuf, CSharpTypeDeclaration)>;
pub(crate) type MemberTypeIndex = Vec<(PathBuf, String)>;
