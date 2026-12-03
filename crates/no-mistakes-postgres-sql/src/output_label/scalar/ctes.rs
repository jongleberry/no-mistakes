use super::super::EnclosingColumnName;
use super::relation::renamed;
use super::single_output;
use crate::idents::ident_key;
use sqlparser::ast::{Cte, Query, TableFactor, TableWithJoins};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SingleOutput {
    Named(String),
    Unnamed,
}

pub(crate) type OuterCteOutputs<'a> = &'a dyn Fn(&str) -> Option<SingleOutput>;

pub(in crate::output_label) struct Ctes<'a> {
    pub(in crate::output_label::scalar) local: &'a [Cte],
    pub(in crate::output_label::scalar) relations: &'a [TableWithJoins],
    pub(in crate::output_label::scalar) before: Option<&'a TableFactor>,
    pub(in crate::output_label::scalar) external: Option<EnclosingColumnName<'a>>,
    pub(in crate::output_label::scalar) external_ctes: Option<OuterCteOutputs<'a>>,
    pub(in crate::output_label::scalar) recursive: bool,
    pub(in crate::output_label::scalar) parent: Option<&'a Ctes<'a>>,
    pub(in crate::output_label::scalar) active: Option<&'a ActiveCte<'a>>,
}

pub(in crate::output_label::scalar) struct ActiveCte<'a> {
    definition: &'a Cte,
    previous: Option<&'a ActiveCte<'a>>,
}

impl<'a> Ctes<'a> {
    pub(in crate::output_label) fn for_from(
        relations: &'a [TableWithJoins],
        external: Option<EnclosingColumnName<'a>>,
        external_ctes: Option<OuterCteOutputs<'a>>,
    ) -> Self {
        Self {
            local: &[],
            relations,
            before: None,
            external,
            external_ctes,
            recursive: false,
            parent: None,
            active: None,
        }
    }

    fn with_cte<T>(
        &self,
        name: &str,
        visit: impl FnOnce(&Ctes<'_>, &Cte) -> Option<T>,
        fallback: impl FnOnce(Option<SingleOutput>) -> Option<T>,
    ) -> Option<T> {
        let local = std::iter::successors(Some(self), |scope| scope.parent).find_map(|scope| {
            scope
                .local
                .iter()
                .enumerate()
                .find(|(_, cte)| ident_key(&cte.alias.name) == name)
                .map(|entry| (scope, entry))
        });
        let Some((owner, (index, cte))) = local else {
            let external = std::iter::successors(Some(self), |scope| scope.parent)
                .find_map(|scope| scope.external_ctes)
                .and_then(|lookup| lookup(name));
            return fallback(external);
        };
        if std::iter::successors(self.active, |active| active.previous)
            .any(|active| std::ptr::eq(active.definition, cte))
        {
            return None;
        }
        let active = ActiveCte {
            definition: cte,
            previous: self.active,
        };
        let visible = Ctes {
            local: if owner.recursive {
                owner.local
            } else {
                &owner.local[..index]
            },
            relations: &[],
            before: None,
            active: Some(&active),
            ..*owner
        };
        visit(&visible, cte)
    }

    pub(in crate::output_label::scalar) fn output(&self, name: &str) -> Option<SingleOutput> {
        self.with_cte(
            name,
            |visible, cte| {
                single_output(&cte.query, Some(visible))
                    .map(|output| renamed(output, Some(&cte.alias)))
            },
            |external| external,
        )
    }

    pub(in crate::output_label::scalar) fn columns(&self, name: &str) -> Option<Vec<String>> {
        self.with_cte(
            name,
            |visible, cte| {
                super::relation::query_columns(&cte.query, Some(&cte.alias), Some(visible))
            },
            |external| match external? {
                SingleOutput::Named(column) => Some(vec![column]),
                SingleOutput::Unnamed => None,
            },
        )
    }
}

pub(in crate::output_label::scalar) fn query_scope<'a>(
    query: &'a Query,
    parent: Option<&'a Ctes<'a>>,
    external_ctes: Option<OuterCteOutputs<'a>>,
) -> Ctes<'a> {
    let with = query.with.as_ref();
    Ctes {
        local: with.map_or(&[], |with| &with.cte_tables),
        relations: &[],
        before: None,
        external: parent.and_then(|scope| scope.external),
        external_ctes: parent
            .and_then(|scope| scope.external_ctes)
            .or(external_ctes),
        recursive: with.is_some_and(|with| with.recursive),
        parent,
        active: parent.and_then(|scope| scope.active),
    }
}

pub(crate) fn cte_single_outputs(
    query: &Query,
    external_ctes: Option<OuterCteOutputs<'_>>,
) -> Vec<(String, Option<SingleOutput>)> {
    let Some(with) = &query.with else {
        return Vec::new();
    };
    let root = query_scope(query, None, external_ctes);
    with.cte_tables
        .iter()
        .enumerate()
        .map(|(index, cte)| {
            let active = ActiveCte {
                definition: cte,
                previous: None,
            };
            let visible = Ctes {
                local: if with.recursive {
                    &with.cte_tables
                } else {
                    &with.cte_tables[..index]
                },
                relations: &[],
                before: None,
                active: Some(&active),
                ..root
            };
            let output = single_output(&cte.query, Some(&visible))
                .map(|output| renamed(output, Some(&cte.alias)));
            (ident_key(&cte.alias.name), output)
        })
        .collect()
}
