use crate::codebase::lang_frontends::declaration_lines::DeclarationRecords;
use crate::fx::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};
mod member_signatures;
mod member_types;
mod parse;
mod records;
mod scopes;
mod type_identity;
mod visibility;
mod walk;
use super::type_model::{CSharpMemberType, CSharpTypeDeclaration};
pub(crate) use member_signatures::{MemberDecl, MemberSignature};
pub(crate) use scopes::Visibility;
use std::ops::Range;
pub(super) use visibility::enclosing_type_name;
pub(super) use visibility::mask_ranges_in_source;

pub(super) struct CSharpDeclarations {
    pub visibility: Visibility,
    pub has_extension: bool,
    pub records: DeclarationRecords,
    pub member_owners: BTreeMap<String, BTreeSet<String>>,
    pub type_declarations: Vec<CSharpTypeDeclaration>,
    pub member_types: Vec<CSharpMemberType>,
    pub mask_ranges: Vec<Range<usize>>,
}

pub(super) use parse::parse_csharp_tree;

#[derive(Default)]
struct DeclSink {
    visibility: Visibility,
    records: DeclarationRecords,
    member_owners: BTreeMap<String, BTreeSet<String>>,
    type_declarations: Vec<CSharpTypeDeclaration>,
    member_types: Vec<CSharpMemberType>,
    type_identities: FxHashMap<usize, String>,
    type_model: bool,
    mask_ranges: Vec<Range<usize>>,
}

pub(super) use walk::extract_csharp_declarations;

pub(super) fn is_type_kind(kind: &str) -> bool {
    matches!(kind, "class" | "struct" | "interface" | "enum" | "delegate")
}
