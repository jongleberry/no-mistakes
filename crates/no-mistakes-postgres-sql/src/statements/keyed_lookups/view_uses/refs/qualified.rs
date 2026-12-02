use super::super::{bindings::JoinOutput, Candidate, Scope};
use super::Audit;
use crate::idents::{ident_key, relation_suffix_key};
use crate::statement_facts::SqlSchemaQualifiedViewRead;
use crate::statements::keyed_lookups::table::column_reference;
use sqlparser::ast::{AccessExpr, Expr, Ident};

mod embedding;
pub(super) use embedding::mark_embedding;

impl Audit {
    pub(super) fn mark_qualified_read<'a>(
        candidates: &mut [Candidate],
        scopes: impl Iterator<Item = &'a Scope>,
        qualifier: &str,
        column: Option<&str>,
    ) {
        let short = relation_suffix_key(qualifier);
        let mut default_binding = false;
        for scope in scopes {
            if let Some(binding) = scope.bindings.get(qualifier) {
                if let Some(index) = binding {
                    if default_binding {
                        record_schema_read(&mut candidates[*index], qualifier, false);
                    } else {
                        candidates[*index].other_use = true;
                    }
                }
                if let Some(output) = scope.join_outputs.get(qualifier) {
                    if let Some(column) = column {
                        record_output_column(output, column, candidates);
                    } else {
                        for &index in &output.candidates {
                            candidates[index].other_use = true;
                        }
                    }
                }
                if let Some(alias) = scope.using_aliases.get(qualifier) {
                    if let Some(column) = column {
                        if let Some(sources) = alias.get(column) {
                            record_using_read(column, sources, candidates);
                        }
                    } else {
                        for (column, sources) in alias.iter() {
                            record_using_read(column, sources, candidates);
                        }
                    }
                }
                break;
            }
            if short != qualifier && !default_binding {
                if let Some(input) = scope
                    .physical_inputs
                    .iter()
                    .find(|input| input.unqualified && input.relation == short)
                {
                    default_binding = true;
                    if let Some(index) = input.candidate {
                        record_schema_read(&mut candidates[index], qualifier, true);
                    }
                }
            }
        }
    }

    pub(in crate::statements::keyed_lookups::view_uses) fn inspect_field_access(
        &mut self,
        root: &Expr,
        access_chain: &[AccessExpr],
    ) {
        let mut prefix = match root {
            Expr::Identifier(name) => vec![name.clone()],
            Expr::CompoundIdentifier(parts) => parts.clone(),
            _ => Vec::new(),
        };
        if !prefix.is_empty() {
            for access in access_chain {
                let AccessExpr::Dot(Expr::Identifier(field)) = access else {
                    break;
                };
                prefix.push(field.clone());
            }
        }
        if prefix.len() > 1 {
            self.inspect_qualified_identifier(&prefix);
            self.row_refs.insert(std::ptr::from_ref(root));
        }
        self.row_refs
            .extend(access_chain.iter().filter_map(|access| match access {
                AccessExpr::Dot(name @ Expr::Identifier(_)) => Some(std::ptr::from_ref(name)),
                _ => None,
            }));
    }

    pub(in crate::statements::keyed_lookups::view_uses) fn inspect_qualified_identifier(
        &mut self,
        parts: &[Ident],
    ) {
        let Some((column, qualifier)) = column_reference(parts) else {
            return;
        };
        Self::mark_qualified_read(
            &mut self.candidates,
            self.selects.iter().rev(),
            &qualifier,
            Some(&ident_key(column)),
        );
    }
}

fn record_schema_read(candidate: &mut Candidate, relation: &str, matches_default_schema: bool) {
    let read = SqlSchemaQualifiedViewRead {
        relation: relation.to_owned(),
        matches_default_schema,
    };
    if !candidate.schema_qualified_reads.contains(&read) {
        candidate.schema_qualified_reads.push(read);
    }
}

pub(super) fn record_using_read(
    column: &str,
    sources: &[super::super::bindings::UsingSource],
    candidates: &mut [Candidate],
) {
    for source in sources {
        let candidate = &mut candidates[source.index];
        if source.is_sole() {
            candidate.other_use = true;
        } else {
            super::bare::add_column_read(candidate, source.read(column));
        }
    }
}

pub(in super::super) fn record_output_column(
    output: &JoinOutput,
    column: &str,
    candidates: &mut [Candidate],
) {
    let merged = output.merged_using.get(column);
    if let Some(sources) = merged {
        record_using_read(column, sources, candidates);
        if !super::super::bindings::catalog_only(sources) {
            return;
        }
    }
    if output.known_columns.contains(column) {
        return;
    }
    for &index in &output.candidates {
        if merged.is_some_and(|sources| sources.iter().any(|source| source.index == index)) {
            continue;
        }
        let candidate = &mut candidates[index];
        if output.renamed {
            candidate.unresolved_column_ownership = true;
        } else {
            record_candidate_column(candidate, column);
        }
    }
}

pub(in super::super) fn record_candidate_column(candidate: &mut Candidate, column: &str) {
    if let Err(at) = candidate
        .unqualified_columns
        .binary_search_by(|name| name.as_str().cmp(column))
    {
        candidate.unqualified_columns.insert(at, column.to_owned());
    }
}
