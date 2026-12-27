use super::RULE_ID;
use crate::codebase::rules::path_filter::GlobMatcher;
use anyhow::{ensure, Result};
use serde::Deserialize;

pub(super) const TS_LINT_DIRECTIVES: [&str; 6] = [
    "eslint-disable",
    "eslint-disable-line",
    "eslint-disable-next-line",
    "oxlint-disable",
    "oxlint-disable-line",
    "oxlint-disable-next-line",
];
pub(super) const DEFAULT_DIRECTIVES: [&str; 17] = [
    "eslint-disable",
    "eslint-disable-line",
    "eslint-disable-next-line",
    "oxlint-disable",
    "oxlint-disable-line",
    "oxlint-disable-next-line",
    "#pragma warning disable",
    "SuppressMessage",
    "swiftlint:disable",
    "swiftlint:disable:this",
    "swiftlint:disable:next",
    "swiftlint:disable:previous",
    "noqa",
    "ruff: noqa",
    "type: ignore",
    "nolint",
    "lint:ignore",
];
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub enum Directive {
    #[serde(rename = "eslint-disable")]
    Eslint,
    #[serde(rename = "eslint-disable-line")]
    EslintLine,
    #[serde(rename = "eslint-disable-next-line")]
    EslintNext,
    #[serde(rename = "oxlint-disable")]
    Oxlint,
    #[serde(rename = "oxlint-disable-line")]
    OxlintLine,
    #[serde(rename = "oxlint-disable-next-line")]
    OxlintNext,
    #[serde(rename = "@ts-ignore")]
    TsIgnore,
    #[serde(rename = "@ts-expect-error")]
    TsExpectError,
    #[serde(rename = "@ts-nocheck")]
    TsNoCheck,
    #[serde(rename = "biome-ignore")]
    BiomeIgnore,
    #[serde(rename = "#pragma warning disable")]
    PragmaWarningDisable,
    #[serde(rename = "SuppressMessage")]
    SuppressMessage,
    #[serde(rename = "swiftlint:disable")]
    SwiftlintDisable,
    #[serde(rename = "swiftlint:disable:this")]
    SwiftlintDisableThis,
    #[serde(rename = "swiftlint:disable:next")]
    SwiftlintDisableNext,
    #[serde(rename = "swiftlint:disable:previous")]
    SwiftlintDisablePrevious,
    #[serde(rename = "noqa")]
    Noqa,
    #[serde(rename = "ruff: noqa")]
    RuffNoqa,
    #[serde(rename = "type: ignore")]
    TypeIgnore,
    #[serde(rename = "nolint")]
    Nolint,
    #[serde(rename = "lint:ignore")]
    LintIgnore,
}
impl Directive {
    pub(super) fn name(&self) -> &'static str {
        match self {
            Self::Eslint => "eslint-disable",
            Self::EslintLine => "eslint-disable-line",
            Self::EslintNext => "eslint-disable-next-line",
            Self::Oxlint => "oxlint-disable",
            Self::OxlintLine => "oxlint-disable-line",
            Self::OxlintNext => "oxlint-disable-next-line",
            Self::TsNoCheck => "@ts-nocheck",
            Self::BiomeIgnore => "biome-ignore",
            Self::TsIgnore => "@ts-ignore",
            Self::TsExpectError => "@ts-expect-error",
            Self::PragmaWarningDisable => "#pragma warning disable",
            Self::SuppressMessage => "SuppressMessage",
            Self::SwiftlintDisable => "swiftlint:disable",
            Self::SwiftlintDisableThis => "swiftlint:disable:this",
            Self::SwiftlintDisableNext => "swiftlint:disable:next",
            Self::SwiftlintDisablePrevious => "swiftlint:disable:previous",
            Self::Noqa => "noqa",
            Self::RuffNoqa => "ruff: noqa",
            Self::TypeIgnore => "type: ignore",
            Self::Nolint => "nolint",
            Self::LintIgnore => "lint:ignore",
        }
    }
}
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(in crate::codebase::rules) struct Options {
    pub files: Vec<String>,
    #[serde(default)]
    pub rule_ids: Vec<String>,
    #[serde(default)]
    pub rule_prefixes: Vec<String>,
    pub directives: Option<Vec<Directive>>,
    #[serde(default)]
    pub ban_blanket_disable: bool,
    pub message: Option<String>,
}
impl Options {
    pub(in crate::codebase::rules) fn validate(&self) -> Result<GlobMatcher> {
        ensure!(
            !self.files.is_empty() && self.files.iter().all(|v| !v.trim().is_empty()),
            "{RULE_ID}: files must contain at least one non-empty glob"
        );
        ensure!(
            self.rule_ids
                .iter()
                .chain(&self.rule_prefixes)
                .all(|v| !v.trim().is_empty()),
            "{RULE_ID}: ruleIds and rulePrefixes must not contain empty entries"
        );
        GlobMatcher::new(&self.files, RULE_ID)
    }
    pub(super) fn enabled(&self, directive: &str) -> bool {
        let directive = match directive {
            "lint:file-ignore" => "lint:ignore",
            "flake8: noqa" => "ruff: noqa",
            other => other,
        };
        self.directives.as_ref().map_or_else(
            || DEFAULT_DIRECTIVES.contains(&directive),
            |values| values.iter().any(|v| v.name() == directive),
        )
    }
    pub(super) fn banned(&self, directive: &str, rule: &str) -> bool {
        // A malformed comma item is not a blanket disable or a matching rule.
        if rule.chars().any(char::is_whitespace) {
            return false;
        }
        self.rule_ids.iter().any(|id| id == rule)
            || self
                .rule_prefixes
                .iter()
                .any(|prefix| rule.starts_with(prefix))
            || (directive == "biome-ignore" && self.banned_biome_category(rule))
    }

    fn banned_biome_category(&self, category: &str) -> bool {
        (category == "lint" && self.ban_blanket_disable)
            || self
                .rule_ids
                .iter()
                .chain(&self.rule_prefixes)
                .any(|protected| {
                    protected
                        .strip_prefix(category)
                        .is_some_and(|rest| rest.starts_with('/'))
                })
    }
}
