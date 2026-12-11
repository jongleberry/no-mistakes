use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CatalogViewColumn {
    pub data_type: String,
    pub ordinal_position: u32,
}

pub(super) fn layout(columns: &BTreeMap<String, CatalogViewColumn>) -> Option<Vec<String>> {
    let mut ordered = vec![None; columns.len()];
    for (name, column) in columns {
        let index = column.ordinal_position.checked_sub(1)? as usize;
        if ordered.get_mut(index)?.replace(name.clone()).is_some() {
            return None;
        }
    }
    ordered.into_iter().collect()
}
