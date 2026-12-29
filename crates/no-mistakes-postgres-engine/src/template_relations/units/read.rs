//! The rows of every text of a file, and of the chains they compose.
use super::{Chain, Unit, Units};
use crate::template_relations::{TemplateRelation, TemplateRelationFacts, Unresolved};
use no_mistakes_postgres_sql::template_relations::{
    sql_partial_relations, sql_template_relations, SqlTemplateRelation,
};

pub(in crate::template_relations) fn read(
    units: Units,
    chains: Vec<Chain>,
    facts: &mut TemplateRelationFacts,
) {
    let Units {
        dynamic,
        texts: units,
        composed: parts,
        trusted_arg_calls: _,
    } = units;
    dynamic.publish(facts);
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
        let mut joined = (chains.iter())
            .filter(|chain| parts.contains(&unit.start) && chain.holds(unit))
            .peekable();
        let is_joined = joined.peek().is_some();
        let chain = joined.find(|chain| !chain.partial);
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
            // Its own text can still name relations before it breaks off.
            if !is_joined {
                own_relations(unit, facts);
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
        // Only the text it joins says whether a comma continues a table list.
        if found.may_list_tables && chain.is_none() {
            facts
                .unresolved
                .insert((unit.line, Unresolved::UnparsedTemplate));
        }
        if found.unread_statement {
            facts
                .unresolved
                .insert((unit.line, Unresolved::UnreadStatement));
        }
        if !parts.contains(&unit.start) && !unit.rendered.unread {
            for (slot, access) in found.dynamic_slots {
                if let Some((line, path)) = unit.members.get(&slot) {
                    if access != no_mistakes_postgres_sql::SqlAccess::Unknown {
                        facts
                            .dynamic_relations
                            .insert((*line, path.clone(), access));
                    }
                }
            }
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
    // The walk can put the text of a `const` on the builder's line, so a row
    // the unit there does not write is only kept when nothing else has it.
    for (line, relation) in composed {
        let name = relation.name.to_lowercase();
        let written = units.iter().any(|unit| {
            (unit.line..=unit.end_line).contains(line)
                && unit.rendered.sql.to_lowercase().contains(&name)
        });
        let known = facts.relations.iter().any(|row| {
            row.name == relation.name
                && row.schema == relation.schema
                && row.access == relation.access
        });
        if written || !known {
            facts.relations.insert(row(*line, relation));
        }
    }
    // A template read only through its chain has no other rows of these.
    // The declared name's line may hold no text, so any line of the chain will do.
    for chain in &chains {
        let Some(&held) = chain.lines.iter().find(|line| inside(**line)) else {
            continue;
        };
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
            facts.unresolved.insert((
                if inside(chain.line) { chain.line } else { held },
                Unresolved::UnreadStatement,
            ));
        }
    }
}

fn row(line: u32, relation: &SqlTemplateRelation) -> TemplateRelation {
    TemplateRelation {
        line,
        schema: relation.schema.clone(),
        name: relation.name.clone(),
        access: relation.access,
    }
}

/// What a template that stops early names, beside the row that says so.
fn own_relations(unit: &Unit, facts: &mut TemplateRelationFacts) {
    let Some(found) = sql_partial_relations(&unit.rendered.sql) else {
        return;
    };
    let relations = found.relations.iter();
    (facts.relations).extend(relations.map(|name| row(unit.source_line(name.line), name)));
    for (qualifier, line, _) in found.qualifiers {
        facts.qualifiers.insert((unit.source_line(line), qualifier));
    }
}

impl Chain {
    /// Whether the text of `unit` is a part of this one.
    fn holds(&self, unit: &Unit) -> bool {
        self.lines.contains(&unit.line)
            && !unit.head.trim().is_empty()
            && self.sql.contains(unit.head.trim())
    }
}
