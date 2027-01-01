use super::Parameters;

impl Parameters {
    pub(crate) fn has_annotations(&self) -> bool {
        !self.annotations.is_empty()
    }
}
