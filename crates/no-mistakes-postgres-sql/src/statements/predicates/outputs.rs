use sqlparser::ast::TableFactor;

#[derive(Default)]
pub(in crate::statements::predicates) struct FromOutputs {
    items: Vec<FromOutput>,
    opaque: bool,
}

impl FromOutputs {
    pub(in crate::statements::predicates) fn base(&mut self, index: usize, columns: &[String]) {
        if columns.is_empty() {
            self.opaque = true;
            return;
        }
        self.items.push(FromOutput {
            owner: OutputOwner::Instance(index),
            columns: columns.to_vec(),
        });
    }

    pub(in crate::statements::predicates) fn factor(&mut self, factor: &TableFactor) {
        let Some(columns) = super::super::derived_columns(factor) else {
            self.opaque = true;
            return;
        };
        self.items.push(FromOutput {
            owner: OutputOwner::NonBase,
            columns,
        });
    }

    pub(in crate::statements::predicates) fn opaque(&mut self) {
        self.opaque = true;
    }

    pub(in crate::statements::predicates) fn item_count(&self) -> usize {
        self.items.len()
    }

    pub(in crate::statements::predicates) fn truncate(&mut self, len: usize) {
        self.items.truncate(len);
    }
}

struct FromOutput {
    owner: OutputOwner,
    columns: Vec<String>,
}

enum OutputOwner {
    Instance(usize),
    NonBase,
}

pub(in crate::statements::predicates) enum BareBinding {
    Current,
    Other,
    Unknown,
}

pub(in crate::statements::predicates) fn bare_binding(
    outputs: &FromOutputs,
    column: &str,
    index: usize,
) -> BareBinding {
    if outputs.opaque {
        return BareBinding::Unknown;
    }
    let mut matches = outputs.items.iter().filter_map(|output| {
        let count = output
            .columns
            .iter()
            .filter(|candidate| candidate.as_str() == column)
            .count();
        (count > 0).then_some((output, count))
    });
    let Some((owner, count)) = matches.next() else {
        return BareBinding::Unknown;
    };
    if count != 1 || matches.next().is_some() {
        return BareBinding::Unknown;
    }
    match owner.owner {
        OutputOwner::NonBase => BareBinding::Other,
        OutputOwner::Instance(owner) if owner == index => BareBinding::Current,
        OutputOwner::Instance(_) => BareBinding::Other,
    }
}
