//! The relations the trusted SQL templates of one TS/JS file name, including
//! templates no executor receives.
use crate::embedded::TrustedSqlTag;
use no_mistakes_postgres_sql::SqlAccess;
use oxc_allocator::Allocator;
use oxc_span::SourceType;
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

#[derive(Debug, Default, PartialEq, Eq)]
pub struct TemplateRelationFacts {
    pub relations: BTreeSet<TemplateRelation>,
    /// Qualifiers of columns whose table the template does not name.
    pub qualifiers: BTreeSet<(u32, String)>,
    pub unresolved: BTreeSet<(u32, Unresolved)>,
}

/// Read every template tagged by one of `tags`, resolved by binding.
pub fn template_relations(
    path: &Path,
    source: &str,
    tags: &[TrustedSqlTag],
) -> TemplateRelationFacts {
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(path).unwrap_or_else(|_| SourceType::ts());
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, source, source_type);
    let mut facts = TemplateRelationFacts::default();
    // A recovered parse still reports what it found, beside the reason.
    if let Some(diagnostic) = parsed.diagnostics.first() {
        let offset = diagnostic.labels.iter().next();
        let line = offset.map_or(1, |label| units::line(source, label.offset() as usize));
        facts.unresolved.insert((line, Unresolved::ParseError));
    }
    if parsed.fatal_error {
        return facts;
    }
    let units = units::collect(&parsed.program, source, tags, &mut facts.unresolved);
    let chains = chains::collect(path, &parsed.program, source, tags);
    units::read(units, chains, &mut facts);
    facts
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
