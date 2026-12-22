use super::rust_aliases::{IncompleteResolution, ModuleUseIndex};

/// The item position is local to its parent. Two cfg alternatives can have the same name.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(super) struct ModuleStep {
    pub(super) ident: String,
    item: usize,
}

impl ModuleStep {
    pub(super) fn new(ident: String, item: usize) -> Self {
        Self { ident, item }
    }
}

impl ModuleUseIndex {
    /// Re-enter the caller's own branch through crate or super. An outside
    /// caller must consider every declaration, including unavailable ones.
    pub(super) fn children<'a>(
        &'a self,
        parent: &'a [ModuleStep],
        name: &'a str,
        caller: &[ModuleStep],
    ) -> Option<impl Iterator<Item = Result<Vec<ModuleStep>, IncompleteResolution>> + 'a> {
        let items = self.modules.get(parent)?.children.get(name)?;
        let pinned = caller
            .strip_prefix(parent)
            .and_then(|rest| rest.first())
            .filter(|step| step.ident == name)
            .map(|step| step.item);
        Some(
            items
                .iter()
                .copied()
                .filter(move |item| pinned.is_none_or(|id| id == *item))
                .map(move |item| {
                    let mut path = parent.to_vec();
                    path.push(ModuleStep::new(name.to_owned(), item));
                    if self.modules.contains_key(&path) {
                        Ok(path)
                    } else {
                        let names: Vec<_> = path.iter().map(|step| step.ident.as_str()).collect();
                        Err(IncompleteResolution::UnresolvedModule(names.join("::")))
                    }
                }),
        )
    }
}
