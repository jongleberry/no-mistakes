use super::{embedding, Audit, Scope};
use crate::idents::{ident_key, object_name_identity, relation_part_key};
use sqlparser::ast::{Expr, Function, SelectItem};

impl Audit {
    pub(super) fn candidate(&self, qualifier: &str) -> Option<usize> {
        self.selects
            .iter()
            .rev()
            .find_map(|scope| scope.bindings.get(qualifier))
            .copied()
            .flatten()
    }

    pub(super) fn whole_row_candidate(&self, name: &str) -> Option<usize> {
        let qualifier = relation_part_key(name);
        for scope in self.selects.iter().rev() {
            if scope.known_columns.contains(name) {
                return None;
            }
            if let Some(index) = scope.bindings.get(&qualifier) {
                return *index;
            }
        }
        None
    }

    pub(super) fn disallow(&mut self, qualifier: &str) {
        if let Some(index) = self.candidate(qualifier) {
            self.candidates[index].other_use = true;
        }
    }

    pub(super) fn inspect_function(&mut self, expr: *const Expr, function: &Function) {
        use embedding::RowArgument;
        let mut embedded_wildcard = None;
        if self.projection_calls.remove(&expr) {
            match embedding::whole_row(function) {
                Some(RowArgument::Bare(row, alias)) => {
                    let name = ident_key(alias);
                    if let Some(index) = self.whole_row_candidate(&name) {
                        let candidate = &mut self.candidates[index];
                        candidate.embedded = true;
                        candidate.row_arguments.push(name);
                        self.row_refs.insert(std::ptr::from_ref(row));
                    }
                }
                Some(RowArgument::Qualified(row, name)) => {
                    if let Some(index) = self.candidate(&object_name_identity(name)) {
                        self.candidates[index].embedded = true;
                        embedded_wildcard = Some(std::ptr::from_ref(name));
                        if let Some(row) = row {
                            self.row_refs.insert(std::ptr::from_ref(row));
                        }
                    }
                }
                None => {}
            }
        }
        for name in embedding::qualified_wildcard_args(function) {
            if embedded_wildcard != Some(std::ptr::from_ref(name)) {
                self.disallow(&object_name_identity(name));
            }
        }
    }

    pub(super) fn inspect_bare_identifier(&mut self, name: &str, expr: *const Expr) {
        let is_output_alias = self.queries.last().is_some_and(|query| {
            query.sort_names.contains(&expr)
                && (query.set_output_only
                    || query.wrapped_outputs.contains(name)
                    || query.retained_scope
                        && self
                            .selects
                            .last()
                            .is_some_and(|scope| scope.output_aliases.contains(name)))
        });
        if is_output_alias {
            return;
        }
        let qualifier = relation_part_key(name);
        for scope in self.selects.iter_mut().rev() {
            if scope.known_columns.contains(name) {
                return;
            }
            if let Some(index) = scope.bindings.get(&qualifier) {
                if let Some(index) = *index {
                    record_bare_row_read(&mut self.candidates, scope, index, name);
                }
                return;
            }
            if scope.inputs > scope.known_inputs {
                if let Some(index) = scope.sole_candidate() {
                    self.candidates[index].other_use = true;
                } else if !scope.candidates.is_empty() {
                    scope.unqualified_columns.insert(name.to_owned());
                }
                return;
            }
        }
    }

    pub(super) fn finish_select(&mut self) {
        let Some(scope) = self.selects.pop() else {
            return;
        };
        let columns: Vec<_> = scope.unqualified_columns.into_iter().collect();
        for index in scope.candidates {
            let candidate_columns = &mut self.candidates[index].unqualified_columns;
            candidate_columns.extend(columns.iter().cloned());
            candidate_columns.sort_unstable();
            candidate_columns.dedup();
        }
    }

    pub(super) fn inspect_projection(&mut self, item: &SelectItem, scope: &Scope) {
        use sqlparser::ast::SelectItemQualifiedWildcardKind as Qualified;
        match item {
            SelectItem::Wildcard(_) => {
                for index in scope.bindings.values().flatten() {
                    self.candidates[*index].other_use = true;
                }
            }
            SelectItem::QualifiedWildcard(Qualified::ObjectName(name), _) => {
                let qualifier = object_name_identity(name);
                if let Some(index) = scope
                    .bindings
                    .get(&qualifier)
                    .copied()
                    .unwrap_or_else(|| self.candidate(&qualifier))
                {
                    self.candidates[index].other_use = true;
                }
            }
            SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => {
                embedding::projection_functions(expr, &mut self.projection_calls);
            }
            _ => {}
        }
    }
}

fn record_bare_row_read(
    candidates: &mut [super::Candidate],
    scope: &Scope,
    index: usize,
    name: &str,
) {
    use crate::statement_facts::SqlBareViewRowRead;
    let mut indices: Vec<_> = scope.bindings.values().flatten().copied().collect();
    indices.sort_unstable();
    indices.dedup();
    let mut opaque_peer = scope.inputs > scope.known_inputs + indices.len();
    let mut peers = Vec::new();
    for peer in indices.into_iter().filter(|peer| *peer != index) {
        let peer = &candidates[peer];
        if peer.column_aliases.is_empty() {
            peers.push(peer.relation.clone());
        } else {
            opaque_peer = true;
        }
    }
    let candidate = &mut candidates[index];
    if opaque_peer || !peers.is_empty() {
        let read = SqlBareViewRowRead {
            name: name.to_owned(),
            peers,
            opaque_peer,
        };
        if !candidate.bare_row_reads.contains(&read) {
            candidate.bare_row_reads.push(read);
        }
    } else {
        candidate.other_use = true;
    }
}
