mod callers;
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
    let mut uncertain = None;
    for name in options
        .selector_attributes
        .iter()
        .filter(|name| **name != options.canonical_attribute)
    {
        let (incoming, value) = flow::site_input(file, site, name, modules, reporter.path);
        if incoming == Field::Absent {
            continue;
        }
        let mut flow = Flow::new(modules, name);
        let sink = flow.target(reporter.path, &site.tag);
        match (incoming, sink) {
            (_, Sink::None) => {}
            (Field::Unknown, Sink::Unresolved)
                if callers::omitted(modules, reporter.path, file, site, name) => {}
            (Field::Replaced, _) if !flow.through_component => {}
            (Field::Present | Field::Replaced, Sink::Intrinsic(path, tag, line)) => {
                let destination = relative_slash_path(reporter.root, path);
                let source = if incoming == Field::Replaced {
                    "This explicit attribute reaches"
                } else {
                    "This spread forwards the attribute to"
                };
                reporter.emit(
                    output,
                    site.line,
                    Some(name),
                    format!(
                        "Use '{}' instead of '{}' for test IDs. {source} <{}> at {}:{}.",
                        options.canonical_attribute, name, tag, destination, line
                    ),
                );
            }
            (Field::Replaced, _) => {}
            _ => {
                uncertain.get_or_insert((name, sink, value));
            }
        }
    }
    if let Some((name, sink, value)) = uncertain {
        let tag = &site.name;
        let canonical = &options.canonical_attribute;
        let message = match sink {
            Sink::Unresolved => format!(
                "Cannot resolve <{tag}> to check whether spreading `{value}` forwards '{name}'. Use a direct import of its implementation or pass only named props, using '{canonical}' for test IDs."
            ),
            Sink::Unknown => format!(
                "Cannot prove where <{tag}> forwards '{name}' from `{value}`. Destructure only the props it needs or pass '{canonical}' directly to the DOM element."
            ),
            _ => format!(
                "Cannot prove whether `{value}` spread on <{tag}> contains '{name}'. List the props explicitly or destructure '{name}' out before spreading and use '{canonical}' for test IDs."
            ),
        };
        reporter.emit(output, site.line, None, message);
    }
}
