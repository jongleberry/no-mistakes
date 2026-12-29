use super::occurrence::TestOccurrence;
use super::selectors::{PlaywrightHelperReference, PlaywrightSelector};
use super::text::PlaywrightTextLocator;
use std::sync::Arc;

#[derive(Clone, Default)]
pub struct CommonOccurrences {
    pub text_locators: Vec<TestOccurrence<PlaywrightTextLocator>>,
}

#[derive(Clone, Default)]
pub struct VariantOccurrences {
    pub urls: Vec<TestOccurrence<String>>,
    pub selectors: Vec<TestOccurrence<PlaywrightSelector>>,
    pub helper_references: Vec<TestOccurrence<PlaywrightHelperReference>>,
}

#[derive(Clone, Default)]
pub struct TestFileOccurrences {
    pub common: Arc<CommonOccurrences>,
    pub variant: Arc<VariantOccurrences>,
}

impl TestFileOccurrences {
    pub fn urls(&self) -> &[TestOccurrence<String>] {
        &self.variant.urls
    }

    pub fn selectors(&self) -> &[TestOccurrence<PlaywrightSelector>] {
        &self.variant.selectors
    }

    pub fn text_locators(&self) -> &[TestOccurrence<PlaywrightTextLocator>] {
        &self.common.text_locators
    }

    pub fn helper_references(&self) -> &[TestOccurrence<PlaywrightHelperReference>] {
        &self.variant.helper_references
    }
}
