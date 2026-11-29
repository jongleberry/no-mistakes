use super::{SchemaCatalog, SqlViewUseFact};

pub(super) enum Verdict {
    Clear,
    Invalid,
    Uncertain(Uncertainty),
}

pub(super) enum Uncertainty {
    Kind,
    Columns,
}

impl Uncertainty {
    pub(super) fn description(&self) -> &'static str {
        match self {
            Self::Kind => "Cannot classify the view as plain or materialized",
            Self::Columns => {
                "Cannot verify unqualified column ownership or ID aliases for the view"
            }
        }
    }

    pub(super) fn error(&self, relation: &str) -> String {
        match self {
            Self::Kind => format!("cannot classify `{relation}` as plain or materialized; add it to the schema catalog or the explicit views lists"),
            Self::Columns => format!("cannot verify unqualified column ownership or ID aliases for `{relation}`; qualify the column references or provide the view definition in the schema catalog"),
        }
    }
}

pub(super) fn plain_view(usage: &SqlViewUseFact, catalog: Option<&SchemaCatalog>) -> Verdict {
    if !usage.whole_row_on_id {
        return Verdict::Invalid;
    }
    let reads_column = |name: &String| {
        usage.unqualified_columns.contains(name) || usage.row_arguments.contains(name)
    };
    if !usage.column_aliases.is_empty() {
        let Some(layout) = catalog.and_then(|catalog| catalog.view_column_layout(&usage.relation))
        else {
            return Verdict::Uncertain(Uncertainty::Columns);
        };
        let mut columns = layout
            .iter()
            .enumerate()
            .map(|(index, name)| (name, usage.column_aliases.get(index).unwrap_or(name)));
        if !columns
            .clone()
            .any(|(name, alias)| name == "id" && alias == "id")
            || columns.any(|(_, alias)| reads_column(alias))
        {
            return Verdict::Invalid;
        }
        return Verdict::Clear;
    }
    if usage.unqualified_columns.is_empty() && usage.row_arguments.is_empty() {
        return Verdict::Clear;
    }
    match catalog.and_then(|catalog| catalog.view_column_names(&usage.relation)) {
        Some(columns) if columns.iter().any(reads_column) => Verdict::Invalid,
        None if !usage.unqualified_columns.is_empty() => Verdict::Uncertain(Uncertainty::Columns),
        _ => Verdict::Clear,
    }
}
