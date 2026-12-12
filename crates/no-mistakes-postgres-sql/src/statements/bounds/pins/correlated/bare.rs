use crate::statements::SqlBareRead;
use sqlparser::tokenizer::Location;
use std::collections::BTreeMap;

pub(super) type BareSites = BTreeMap<String, Vec<Location>>;

pub(super) fn read(column: String, sites: Vec<Location>) -> SqlBareRead {
    SqlBareRead {
        column,
        tables: Vec::new(),
        sites,
    }
}
