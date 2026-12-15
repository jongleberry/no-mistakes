use no_mistakes_postgres_engine::{SchemaCatalog, SqlRelationPredicateFact};

pub(super) enum JoinPrefix {
    None,
    Resolved {
        aliases: Vec<String>,
        replaced: Vec<String>,
    },
    Unresolved(Vec<String>),
}

impl JoinPrefix {
    pub(super) fn has_unresolved(&self) -> bool {
        matches!(self, Self::Unresolved(_))
    }

    pub(super) fn aliases(&self) -> &[String] {
        match self {
            Self::Resolved { aliases, .. } | Self::Unresolved(aliases) => aliases,
            Self::None => &[],
        }
    }

    pub(super) fn physical_name<'a>(&'a self, visible: &'a str) -> Option<&'a str> {
        match self {
            Self::None => Some(visible),
            Self::Unresolved(_) => None,
            Self::Resolved { aliases, replaced } => {
                if let Some(index) = aliases.iter().position(|alias| alias == visible) {
                    return Some(&replaced[index]);
                }
                (!replaced.iter().any(|name| name == visible)).then_some(visible)
            }
        }
    }

    pub(super) fn has_resolved_alias(&self, visible: &str) -> bool {
        matches!(
            self,
            Self::Resolved { aliases, .. } if aliases.iter().any(|alias| alias == visible)
        )
    }
}

pub(super) fn full_column_layout(catalog: &SchemaCatalog, name: &str) -> Option<Vec<String>> {
    if let Some(table) = catalog.relation(name) {
        if table.columns.is_empty()
            || table.columns.first()?.ordinal_position == 0
            || table
                .columns
                .windows(2)
                .any(|pair| pair[0].ordinal_position == pair[1].ordinal_position)
        {
            return None;
        }
        return Some(table.columns.iter().map(|c| c.name.clone()).collect());
    }
    catalog
        .view_column_layout(name)
        .filter(|layout| !layout.is_empty())
        .map(|layout| layout.to_vec())
}

pub(super) fn resolve_join_prefix(
    relations: &[SqlRelationPredicateFact],
    index: usize,
    catalog: Option<&SchemaCatalog>,
) -> JoinPrefix {
    let Some((members, alias_cols)) = &relations[index].join_alias_columns else {
        return JoinPrefix::None;
    };
    if members.is_empty() {
        return JoinPrefix::Unresolved(alias_cols.clone());
    }
    let Some(catalog) = catalog else {
        return JoinPrefix::Unresolved(alias_cols.clone());
    };
    let mut offset = 0usize;
    for &member in members {
        let Some(cols) = relations
            .get(member)
            .and_then(|peer| full_column_layout(catalog, &peer.table))
        else {
            return JoinPrefix::Unresolved(alias_cols.clone());
        };
        if member == index {
            if offset >= alias_cols.len() {
                return JoinPrefix::None;
            }
            let count = (alias_cols.len() - offset).min(cols.len());
            return JoinPrefix::Resolved {
                aliases: alias_cols[offset..offset + count].to_vec(),
                replaced: cols[..count].to_vec(),
            };
        }
        offset += cols.len();
    }
    JoinPrefix::Unresolved(alias_cols.clone())
}
