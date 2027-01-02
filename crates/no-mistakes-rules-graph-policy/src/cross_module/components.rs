mod flow;
mod resolve;

use super::exports::Modules;
use super::{AnalysisDiagnostics, Reporter};
use anyhow::{ensure, Result};
use flow::{Field, Flow, Sink};
use no_mistakes_core::codebase::ts_source::facts::cross_module::jsx::{FileFacts, Site};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::schema::RuleDef;
use serde::Deserialize;

pub const RULE_ID: &str = "playwright-consistent-component-attribute";

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct SelectorOptions {
    canonical_attribute: String,
    selector_attributes: Vec<String>,
}

impl Default for SelectorOptions {
    fn default() -> Self {
        Self {
            canonical_attribute: "data-pw".into(),
            selector_attributes: vec!["data-testid".into(), "data-pw".into()],
        }
    }
}

pub(crate) fn selector_options(rule: &RuleDef) -> Result<SelectorOptions> {
    let options: SelectorOptions = rule.strict_rule_options()?;
    ensure!(
        !options.canonical_attribute.trim().is_empty(),
        "{}: options.canonicalAttribute must be nonempty",
        rule.rule
    );
    ensure!(
        options
            .selector_attributes
            .iter()
            .all(|name| !name.trim().is_empty()),
        "{}: options.selectorAttributes must contain only nonempty names",
        rule.rule
    );
    Ok(options)
}

pub(super) fn check(
    modules: &Modules<'_>,
    reporter: &Reporter<'_>,
    options: &SelectorOptions,
    output: &mut AnalysisDiagnostics,
    file: &FileFacts,
) {
    for site in &file.uses {
        check_site(modules, reporter, options, output, file, site);
    }
}

fn check_site<'a>(
    modules: &Modules<'a>,
    reporter: &Reporter<'a>,
    options: &SelectorOptions,
    output: &mut AnalysisDiagnostics,
    file: &'a FileFacts,
    site: &'a Site,
) {
    let mut uncertain = false;
    for name in options
        .selector_attributes
        .iter()
        .filter(|name| **name != options.canonical_attribute)
    {
        let incoming = flow::site_input(file, site, name, modules, reporter.path);
        if incoming == Field::Absent {
            continue;
        }
        let mut flow = Flow::new(modules, name);
        let sink = flow.target(reporter.path, &site.tag);
        match (incoming, sink) {
            (_, Sink::None) => {}
            (Field::Replaced, _) if !flow.through_component => {}
            (Field::Present | Field::Replaced, Sink::Intrinsic(path, tag, line)) => {
                let destination = relative_slash_path(reporter.root, path);
                reporter.emit(output, site.line, Some(name), format!(
                    "Use '{}' instead of '{}' for test IDs. This spread forwards the attribute to <{}> at {}:{}.",
                    options.canonical_attribute, name, tag, destination, line
                ));
            }
            (Field::Replaced, _) => {}
            _ => uncertain = true,
        }
    }
    if uncertain {
        reporter.emit(output, site.line, None, format!(
            "Cannot tell whether this component spread forwards a non-canonical test ID. Make the props and forwarding target static, or replace the spread with an explicit '{}' attribute.",
            options.canonical_attribute
        ));
    }
}
