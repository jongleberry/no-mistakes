//! Each trusted template, and each string appended to one, is read on its own.
use super::tags::{Bindings, Trust};
use super::{TemplateRelation, TemplateRelationFacts, Unresolved};
use crate::embedded::TrustedSqlTag;
use no_mistakes_postgres_sql::template_relations::{
    sql_template_relations, RenderedTemplate, SqlTemplateRelation,
};
use oxc_ast::{ast, AstKind};
use oxc_semantic::SemanticBuilder;
use std::cell::OnceCell;
use std::collections::{BTreeSet, HashSet};

mod appends;
mod fragments;
mod pieces;
mod receivers;

/// One text to parse, starting on `line`.
pub(super) struct Unit {
    pub(super) line: u32,
    pub(super) end_line: u32,
    /// Where its literal starts in the source.
    pub(super) start: u32,
    /// The source line of each line of the text.
    pub(super) lines: Vec<u32>,
    /// The first literal piece, to find the unit inside a composed chain.
    pub(super) head: String,
    pub(super) rendered: RenderedTemplate,
}

impl Unit {
    /// The source line of the one-based `line` of the text.
    fn source_line(&self, line: u32) -> u32 {
        let index = (line as usize).saturating_sub(1);
        *self.lines.get(index).unwrap_or(&self.end_line)
    }
}

/// Every text of a file, and which of them a builder is composed from.
#[derive(Default)]
pub(super) struct Units {
    pub(super) texts: Vec<Unit>,
    pub(super) composed: HashSet<u32>,
}

/// What a composed `.append` chain adds: relations at their source lines, and
/// the text of the chain with the lines it covers.
pub(super) struct Chain {
    pub(super) sql: String,
    pub(super) lines: BTreeSet<u32>,
    pub(super) relations: Vec<(u32, SqlTemplateRelation)>,
    /// The line the chain starts on.
    pub(super) line: u32,
    pub(super) qualifiers: Vec<(u32, String)>,
    pub(super) dynamic_lines: Vec<u32>,
    pub(super) unread_statement: bool,
}

pub(super) fn line(source: &str, offset: usize) -> u32 {
    no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(source, offset)
}

pub(super) fn collect<'a>(
    program: &'a ast::Program<'a>,
    source: &str,
    tags: &[TrustedSqlTag],
    unresolved: &mut BTreeSet<(u32, Unresolved)>,
) -> Units {
    let built = SemanticBuilder::new().with_build_nodes(true).build(program);
    let bindings = Bindings {
        semantic: &built.semantic,
        tags,
        imports: OnceCell::new(),
    };
    let mut units = Units::default();
    for node in built.semantic.nodes().iter() {
        match node.kind() {
            AstKind::TaggedTemplateExpression(tagged) => match bindings.tag(&tagged.tag) {
                Trust::Trusted => units.texts.push(bindings.template(&tagged.quasi, source)),
                Trust::Unknown => {
                    let start = tagged.quasi.span.start as usize;
                    unresolved.insert((line(source, start), Unresolved::UnknownTag));
                }
                Trust::Other => {}
            },
            AstKind::CallExpression(call) => {
                bindings.appended(call, source, &mut units, unresolved);
            }
            _ => {}
        }
    }
    units
}

pub(super) fn read(units: Units, chains: Vec<Chain>, facts: &mut TemplateRelationFacts) {
    let Units {
        texts: units,
        composed: parts,
    } = units;
    let row = |line, relation: &SqlTemplateRelation| TemplateRelation {
        line,
        schema: relation.schema.clone(),
        name: relation.name.clone(),
        access: relation.access,
    };
    let inside = |line| {
        units
            .iter()
            .any(|unit| (unit.line..=unit.end_line).contains(&line))
    };
    let mut composed = Vec::new();
    for chain in &chains {
        composed.extend(chain.relations.iter().filter(|(line, _)| inside(*line)));
    }
    for unit in &units {
        let chain = chains.iter().find(|chain| {
            parts.contains(&unit.start)
                && chain.lines.contains(&unit.line)
                && !unit.head.trim().is_empty()
                && chain.sql.contains(unit.head.trim())
        });
        if unit.rendered.unread {
            facts
                .unresolved
                .insert((unit.line, Unresolved::UnreadInterpolation));
        }
        let Some(found) = sql_template_relations(&unit.rendered.sql) else {
            if chain.is_none() {
                facts
                    .unresolved
                    .insert((unit.line, Unresolved::UnparsedTemplate));
            }
            continue;
        };
        for relation in &found.relations {
            let line = unit.source_line(relation.line);
            // The chain knows what its whole statement does to the name.
            let in_chain =
                chain
                    .iter()
                    .flat_map(|chain| &chain.relations)
                    .any(|(other_line, other)| {
                        *other_line == line
                            && other.name == relation.name
                            && other.schema == relation.schema
                    });
            if !in_chain {
                facts.relations.insert(row(line, relation));
            }
        }
        if found.unread_statement {
            facts
                .unresolved
                .insert((unit.line, Unresolved::UnreadStatement));
        }
        for (line, _) in found.dynamic_names {
            facts
                .unresolved
                .insert((unit.source_line(line), Unresolved::DynamicRelation));
        }
        for (qualifier, line, _) in found.qualifiers {
            facts.qualifiers.insert((unit.source_line(line), qualifier));
        }
    }
    for (line, relation) in composed {
        facts.relations.insert(row(*line, relation));
    }
    // A template read only through its chain has no other rows of these.
    for chain in chains.iter().filter(|chain| inside(chain.line)) {
        for &line in chain.dynamic_lines.iter().filter(|line| inside(**line)) {
            facts.unresolved.insert((line, Unresolved::DynamicRelation));
        }
        for (line, qualifier) in chain.qualifiers.iter().filter(|(line, _)| inside(*line)) {
            facts.qualifiers.insert((*line, qualifier.clone()));
        }
        let reported = chain.lines.iter().any(|line| {
            facts
                .unresolved
                .contains(&(*line, Unresolved::UnreadStatement))
        });
        if chain.unread_statement && !reported {
            facts
                .unresolved
                .insert((chain.line, Unresolved::UnreadStatement));
        }
    }
}
