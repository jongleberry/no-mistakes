use super::super::integration::VitestSetupField;
use super::{ProjectTestFilter, Result, VitestGlobSet};

impl ProjectTestFilter {
    #[doc(hidden)]
    pub fn uses_setup(&self, path: &str, field: VitestSetupField) -> bool {
        // A miss against a guessed root cannot prove that a test runs only under typecheck.
        field != VitestSetupField::SetupFiles
            || self.unread_root
            || !self
                .typecheck
                .as_ref()
                .is_some_and(|suite| suite.is_match(path))
            || self.runs_at_runtime(path)
    }

    fn runs_at_runtime(&self, path: &str) -> bool {
        self.runtime_include
            .as_ref()
            .map_or_else(|| self.primary_includes(path), |set| set.is_match(path))
            && !self.exclude.as_ref().is_some_and(|set| set.is_match(path))
    }

    pub(crate) fn with_typecheck(
        mut self,
        filter: Self,
        runtime: Option<&[String]>,
        unread_root: bool,
    ) -> Result<Self> {
        self.unread_root = unread_root;
        self.typecheck = Some(Box::new(filter));
        self.runtime_include = runtime.map(VitestGlobSet::build).transpose()?;
        Ok(self)
    }
}
