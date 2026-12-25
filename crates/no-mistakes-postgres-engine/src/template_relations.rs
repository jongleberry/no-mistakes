//! The relations the trusted SQL templates of one TS/JS file name, including
//! templates no executor receives.
use crate::embedded::TrustedSqlTag;
use no_mistakes_postgres_sql::SqlAccess;
use oxc_ast::ast::Program;
use std::collections::BTreeSet;
use std::path::Path;

mod chains;
mod tags;
mod units;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TemplateRelation {
    pub line: u32,
    pub schema: Option<String>,
    pub name: String,
    pub access: SqlAccess,
}

/// Why a part of a file says nothing, or less than all, about its relations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unresolved {
    ParseError,
    UnknownTag,
    UnparsedTemplate,
    DynamicRelation,
    UnreadInterpolation,
    UnreadAppend,
    UnreadStatement,
}

impl Unresolved {
    pub fn code(self) -> &'static str {
        match self {
            Self::ParseError => "parse-error",
            Self::UnknownTag => "unknown-tag",
            Self::UnparsedTemplate => "unparsed-template",
            Self::DynamicRelation => "dynamic-relation",
            Self::UnreadInterpolation => "unread-interpolation",
            Self::UnreadAppend => "unread-append",
            Self::UnreadStatement => "unread-statement",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TemplateRelationFacts {
    pub relations: BTreeSet<TemplateRelation>,
    /// Qualifiers of columns whose table the template does not name.
    pub qualifiers: BTreeSet<(u32, String)>,
    pub unresolved: BTreeSet<(u32, Unresolved)>,
}

/// What the parser said about a program it could only partly read.
#[derive(Debug, Clone, Copy)]
pub struct ParseFailure {
    /// Byte offset of its first diagnostic.
    pub offset: Option<usize>,
}

/// Read every template tagged by one of `tags`, resolved by binding, from a
/// program the caller has parsed from `source`.
pub fn template_relations_from_program(
    path: &Path,
    program: &Program<'_>,
    source: &str,
    tags: &[TrustedSqlTag],
    failure: Option<ParseFailure>,
) -> TemplateRelationFacts {
    let mut facts = TemplateRelationFacts::default();
    // A recovered parse still reports what it found, beside the reason.
    if let Some(failure) = failure {
        let line = failure
            .offset
            .map_or(1, |offset| units::line(source, offset));
        facts.unresolved.insert((line, Unresolved::ParseError));
    }
    let units = units::collect(program, source, tags, &mut facts.unresolved);
    let chains = chains::collect(path, program, source, tags);
    units::read(units, chains, &mut facts);
    facts
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
