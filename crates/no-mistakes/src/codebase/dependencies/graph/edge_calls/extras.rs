/// Rarely populated call-site metadata, allocated out-of-line only when at
/// least one alternative or provenance list is non-empty.
#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct CallSiteExtras {
    pub alternatives: Vec<ResolvedCallSite>,
    pub returned_from: Vec<(Arc<str>, Arc<str>)>,
    pub typed_from: Vec<(Arc<str>, Arc<str>)>,
    pub returned_member_from: Vec<(Arc<str>, Arc<str>, Arc<str>)>,
}

impl CallSiteExtras {
    pub fn is_empty(&self) -> bool {
        self.alternatives.is_empty()
            && self.returned_from.is_empty()
            && self.typed_from.is_empty()
            && self.returned_member_from.is_empty()
    }
}

impl ResolvedCallSite {
    pub fn alternatives(&self) -> &[ResolvedCallSite] {
        self.extras
            .as_deref()
            .map_or(&[], |extras| extras.alternatives.as_slice())
    }

    pub fn returned_from(&self) -> &[(Arc<str>, Arc<str>)] {
        self.extras
            .as_deref()
            .map_or(&[], |extras| extras.returned_from.as_slice())
    }

    pub fn typed_from(&self) -> &[(Arc<str>, Arc<str>)] {
        self.extras
            .as_deref()
            .map_or(&[], |extras| extras.typed_from.as_slice())
    }

    pub fn returned_member_from(&self) -> &[(Arc<str>, Arc<str>, Arc<str>)] {
        self.extras
            .as_deref()
            .map_or(&[], |extras| extras.returned_member_from.as_slice())
    }

    pub fn target_node(&self) -> Option<&NodeId> {
        self.target_node.as_deref()
    }

    pub(crate) fn extras_mut(&mut self) -> &mut CallSiteExtras {
        self.extras.get_or_insert_with(Box::default)
    }

    pub(crate) fn set_alternatives(&mut self, alternatives: Vec<ResolvedCallSite>) {
        if alternatives.is_empty() {
            if let Some(extras) = self.extras.as_mut() {
                extras.alternatives.clear();
                if extras.is_empty() {
                    self.extras = None;
                }
            }
        } else {
            self.extras_mut().alternatives = alternatives;
        }
    }

    pub(crate) fn clear_alternatives(&mut self) {
        if let Some(extras) = self.extras.as_mut() {
            extras.alternatives.clear();
            if extras.is_empty() {
                self.extras = None;
            }
        }
    }

    pub(crate) fn clear_provenance(&mut self) {
        if let Some(extras) = self.extras.as_mut() {
            extras.typed_from.clear();
            extras.returned_member_from.clear();
            if extras.is_empty() {
                self.extras = None;
            }
        }
    }

    pub(crate) fn clear_all_extras(&mut self) {
        self.extras = None;
    }

    pub(crate) fn shrink_extras(&mut self) {
        let Some(extras) = self.extras.as_mut() else {
            return;
        };
        if extras.is_empty() {
            self.extras = None;
            return;
        }
        extras.alternatives.shrink_to_fit();
        extras.returned_from.shrink_to_fit();
        extras.typed_from.shrink_to_fit();
        extras.returned_member_from.shrink_to_fit();
        for alternative in &mut extras.alternatives {
            alternative.shrink_extras();
        }
    }
}
