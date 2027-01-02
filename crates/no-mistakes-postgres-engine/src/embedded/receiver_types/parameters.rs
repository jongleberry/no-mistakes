use super::callable::Step;
use super::{Parameters, Requirement, Type};

impl Parameters {
    pub(crate) fn has_annotations(&self) -> bool {
        !self.annotations.is_empty()
    }

    pub(crate) fn replacement_requirement(
        &self,
        start: u32,
        mut path: Vec<String>,
        suffix: Vec<String>,
    ) -> Option<Requirement> {
        path.extend(suffix);
        self.requirement(start, path)
    }

    pub(crate) fn invocation_requirement(
        &self,
        start: u32,
        path: Vec<String>,
        awaited: bool,
        method: Option<&super::MethodCall>,
        suffix: Vec<String>,
    ) -> Option<Requirement> {
        let mut requirement = self.requirement(start, path)?;
        requirement.ty = if let Some(method) = method {
            Type::Call(Box::new(requirement.ty), method.to_owned(), awaited)
        } else {
            Type::Project(Box::new(requirement.ty), Step::Invoke(awaited))
        };
        requirement.path = suffix;
        Some(requirement)
    }
}
