use super::{Policy, TrackedFiles};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde_yaml::Value;

#[derive(Default)]
pub(super) struct Out {
    pub(super) findings: Vec<RuleFinding>,
    pub(super) undecidable: Vec<RuleFinding>,
}

pub(super) struct Ctx<'a> {
    pub(super) rel: &'a str,
    pub(super) doc: Option<&'a crate::yaml_document::Document>,
    pub(super) policy: &'a Policy,
    pub(super) root: &'a Value,
    pub(super) tracked: Option<&'a dyn TrackedFiles>,
}
