pub(super) mod bare;
mod grouping;
mod names;
pub(super) mod qualified;

use super::{embedding, Audit, Scope};
use crate::idents::{ident_key, relation_part_key};
use crate::statements::keyed_lookups::query::outputs::wildcard_owners::local_relation_key;
use bare::bare_read;
use sqlparser::ast::{Expr, Function, FunctionArg, FunctionArguments, SelectItem};

impl Audit {
    pub(super) fn candidate(&self, qualifier: &str) -> Option<usize> {
        self.selects
            .iter()
            .rev()
            .find_map(|scope| scope.bindings.get(qualifier))
            .copied()
            .flatten()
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
        if let Some(output) = scope.join_outputs.get(qualifier) {
            for &index in &output.candidates {
                candidates[index].other_use = true;
            }
        }
        if let Some(alias) = scope.using_aliases.get(qualifier) {
            for (column, sources) in alias.iter() {
                qualified::record_using_read(column, sources, candidates);
            }
        }
    }

    pub(super) fn inspect_function(&mut self, expr: *const Expr, function: &Function) {
        use embedding::RowArgument;
        if let FunctionArguments::List(args) = &function.args {
            for arg in &args.args {
                if let FunctionArg::ExprNamed {
                    name: name @ Expr::Identifier(_),
                    ..
                } = arg
                {
                    self.row_refs.insert(std::ptr::from_ref(name));
                }
            }
        }
        let mut embedded_wildcard = None;
        if self.projection_calls.remove(&expr) {
            match embedding::whole_row(function) {
                Some(RowArgument::Bare(row, alias)) => {
                    let name = ident_key(alias);
                    if let Some(index) = self.candidate(&relation_part_key(&name)) {
                        let read = bare_read(&self.selects, index, name.clone());
                        self.candidates[index].row_arguments.push(read);
                        names::record_peer_reads(
                            &self.selects,
                            name.as_str(),
                            Some(index),
                            &mut self.candidates,
                        );
                        self.row_refs.insert(std::ptr::from_ref(row));
                    }
                }
                Some(RowArgument::Qualified(row, name)) => {
                    if let Some(index) = self.candidate(&local_relation_key(name)) {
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
                self.disallow_wildcard(&local_relation_key(name));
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
                for index in scope.candidates.iter().chain(
                    scope
                        .join_outputs
                        .values()
                        .flat_map(|output| &output.candidates),
                ) {
                    self.candidates[*index].other_use = true;
                }
            }
            SelectItem::QualifiedWildcard(Qualified::ObjectName(name), _) => {
                let qualifier = local_relation_key(name);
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

impl Scope {
    pub(super) fn sole_candidate(&self) -> Option<usize> {
        (self.inputs == self.known_inputs + 1)
            .then(|| self.bindings.values().flatten().next().copied())
            .flatten()
    }
}

pub(super) fn row_candidates<'a>(
    scope: &'a Scope,
    qualifier: &str,
) -> impl Iterator<Item = usize> + 'a {
    let direct = scope.bindings.get(qualifier).copied().flatten();
    let joined = scope.join_outputs.get(qualifier);
    let using = scope.using_aliases.get(qualifier);
    direct
        .into_iter()
        .chain(
            joined
                .into_iter()
                .flat_map(|output| output.candidates.iter().copied()),
        )
        .chain(
            using
                .into_iter()
                .flat_map(|columns| columns.values().flatten().map(|source| source.index)),
        )
}

pub(super) fn using_column_reads<'a>(
    scope: &'a Scope,
    qualifier: &str,
    index: usize,
) -> impl Iterator<Item = Option<crate::statement_facts::SqlBareViewRowRead>> + 'a {
    scope
        .using_aliases
        .get(qualifier)
        .into_iter()
        .flat_map(|columns| columns.iter())
        .flat_map(move |(name, sources)| {
            sources
                .iter()
                .filter(move |source| source.index == index)
                .map(move |source| (!source.is_sole()).then(|| source.read(name)))
        })
}
