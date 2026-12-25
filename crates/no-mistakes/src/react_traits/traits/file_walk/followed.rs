//! The children that only the trait report follows, per component of one file.

use crate::codebase::ts_source::facts::react_analysis::component::RenderedChild;
use crate::react_traits::analyze::components::ComponentDef;
use crate::react_traits::analyze::same_file::SameFile;
use std::collections::HashSet;

pub(super) struct Followed {
    /// Each child with the name it was written with.
    found: Vec<Vec<(String, RenderedChild)>>,
    /// The names that are bound inside each component. A use of one of them
    /// there is not the module-level declaration.
    bound: Vec<HashSet<String>>,
}

impl Followed {
    pub(super) fn new(components: usize) -> Self {
        Self {
            found: vec![Vec::new(); components],
            bound: vec![HashSet::new(); components],
        }
    }

    pub(super) fn add(&mut self, components: &[usize], child: (String, RenderedChild)) {
        for &index in components {
            self.found[index].push(child.clone());
        }
    }

    pub(super) fn bind(&mut self, components: &[usize], name: &str) {
        for &index in components {
            self.bound[index].insert(name.to_string());
        }
    }

    pub(super) fn finish(
        self,
        defs: &[ComponentDef],
        same_file: &SameFile<'_>,
    ) -> Vec<Vec<RenderedChild>> {
        defs.iter()
            .zip(self.found.into_iter().zip(self.bound))
            .map(|(def, (mut found, bound))| {
                found.extend(same_file.stands_for(def.span));
                found
                    .into_iter()
                    .filter(|(written, _)| !bound.contains(written))
                    .map(|(_, child)| child)
                    .collect()
            })
            .collect()
    }
}
