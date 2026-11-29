use super::{embedding, Audit, Scope};
use crate::idents::{ident_key, object_name_identity, relation_part_key};
use crate::statement_facts::SqlBareViewRowRead;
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

    fn whole_row_candidate(&self, name: &str) -> Option<usize> {
        if self
            .selects
            .iter()
            .any(|scope| scope.known_columns.contains(name))
        {
            return None;
        }
        self.candidate(&relation_part_key(name))
    }

    pub(super) fn disallow(&mut self, qualifier: &str) {
        if let Some(index) = self.candidate(qualifier) {
            self.candidates[index].other_use = true;
        }
    }

    pub(super) fn disallow_wildcard(&mut self, qualifier: &str) {
        if let Some(scope) = self
            .selects
            .iter()
            .rev()
            .find(|scope| scope.bindings.contains_key(qualifier))
        {
            Self::mark_wildcard(&mut self.candidates, scope, qualifier);
        }
    }

    fn mark_wildcard(candidates: &mut [super::Candidate], scope: &Scope, qualifier: &str) {
        if let Some(index) = scope.bindings.get(qualifier).copied().flatten() {
            candidates[index].other_use = true;
        }
        if let Some(indexes) = scope.join_outputs.get(qualifier) {
            for &index in indexes {
                candidates[index].other_use = true;
            }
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
                        let read = bare_read(&self.selects, index, name);
                        self.candidates[index].row_arguments.push(read);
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
                self.disallow_wildcard(&object_name_identity(name));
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
        for position in (0..self.selects.len()).rev() {
            let scope = &mut self.selects[position];
            if scope.known_columns.contains(name) {
                return;
            }
            if let Some(index) = scope.bindings.get(&qualifier).copied() {
                if let Some(index) = index {
                    record_bare_row_read(
                        &mut self.candidates[index],
                        bare_read(&self.selects, index, name.to_owned()),
                    );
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
                for index in scope
                    .candidates
                    .iter()
                    .chain(scope.join_outputs.values().flatten())
                {
                    self.candidates[*index].other_use = true;
                }
            }
            SelectItem::QualifiedWildcard(Qualified::ObjectName(name), _) => {
                let qualifier = object_name_identity(name);
                if scope.bindings.contains_key(&qualifier) {
                    Self::mark_wildcard(&mut self.candidates, scope, &qualifier);
                } else {
                    self.disallow_wildcard(&qualifier);
                }
            }
            SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => {
                embedding::projection_functions(expr, &mut self.projection_calls);
            }
            _ => {}
        }
    }
}

fn bare_read(scopes: &[Scope], index: usize, name: String) -> SqlBareViewRowRead {
    let mut peers = Vec::new();
    let mut opaque_peer = false;
    for scope in scopes {
        for (other, relation) in &scope.physical_inputs {
            if *other != Some(index) {
                peers.push(relation.clone());
            }
        }
        opaque_peer |= scope.inputs > scope.known_inputs + scope.physical_inputs.len();
    }
    peers.sort_unstable();
    peers.dedup();
    SqlBareViewRowRead {
        name,
        peers,
        opaque_peer,
    }
}

fn record_bare_row_read(candidate: &mut super::Candidate, read: SqlBareViewRowRead) {
    if read.opaque_peer || !read.peers.is_empty() {
        if !candidate.bare_row_reads.contains(&read) {
            candidate.bare_row_reads.push(read);
        }
    } else {
        candidate.other_use = true;
    }
}
