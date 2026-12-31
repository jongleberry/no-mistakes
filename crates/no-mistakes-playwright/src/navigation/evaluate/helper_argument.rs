use super::expressions::UNREADABLE_PART;
use super::navigations::uses_project_page;
use super::playwright::is_page;
use super::{Arguments, Evaluator, Site, Value, Values};
use crate::navigation::ir::{Expr, List};
use crate::playwright_urls::callee::is_candidate_url;
use crate::playwright_urls::callee::{navigation_helper, NavigationHelper};

/// Whether a non-URL helper argument can still be an unreadable destination.
pub(super) fn is_unreadable(slot: &Values, value: Value, texts: &[String]) -> bool {
    match value {
        Value::Unknown => !slot.iter().any(is_page),
        Value::Text(id) => {
            let text = &texts[id as usize];
            !is_candidate_url(text) && text.contains(UNREADABLE_PART)
        }
        _ => false,
    }
}

impl Evaluator<'_> {
    pub(super) fn navigation_helper(&self, (file, call): Site) -> Option<NavigationHelper<'_>> {
        let helpers = self.modules.navigation_helpers();
        if helpers.is_empty() {
            return None;
        }
        let facts = self.facts(file);
        let index = facts
            .callees
            .binary_search_by_key(&call, |&(id, _)| id)
            .ok()?;
        navigation_helper(facts.text(facts.callees[index].1), helpers)
    }

    pub(super) fn record_helper(
        &mut self,
        site: Site,
        inputs: List,
        arguments: &Arguments,
        destination: Option<usize>,
    ) {
        // A configured index selects the argument. Otherwise, like the literal
        // collector, take the first URL-bearing one, since a label can precede it.
        let page = arguments.given.first().is_some_and(uses_project_page);
        // A single remaining argument can be relative. With several, a
        // label must not become a route just because the path is unknown.
        let remaining = &self.list(site.0, inputs)[usize::from(page)..];
        let values = if let Some(index) = destination {
            let all = self.list(site.0, inputs);
            let absent = all
                .get(index)
                .is_none_or(|id| matches!(self.expression(site.0, *id), Expr::Undefined));
            if absent && !arguments.missing.contains(Value::Unknown) {
                self.navigations.remove(&site);
                return;
            }
            arguments.get(index)
        } else {
            match remaining {
                [id] if !matches!(self.expression(site.0, *id), Expr::Undefined) => {
                    arguments.get(usize::from(page))
                }
                [_, _, ..] => self.helper_urls(arguments, usize::from(page)),
                _ => {
                    self.navigations.remove(&site);
                    return;
                }
            }
        };
        self.navigations.insert(site, (values, page));
    }

    fn helper_urls(&self, arguments: &Arguments, start: usize) -> Values {
        let mut urls = Values::default();
        for slot in arguments
            .given
            .iter()
            .skip(start)
            .chain([&arguments.missing])
        {
            // A loop can put a path here on one iteration and a label on
            // another. Only stop if every alternative is a destination.
            let mut certain = !slot.is_empty();
            for value in slot.iter() {
                if matches!(value, Value::Text(id) if is_candidate_url(&self.texts[id as usize])) {
                    urls.insert(value);
                } else {
                    // An unknown or partly unreadable argument may itself be
                    // the destination. Keep the warning even if a later URL is certain.
                    if super::helper_argument::is_unreadable(slot, value, &self.texts) {
                        urls.insert(value);
                    }
                    certain = false;
                }
            }
            if certain {
                return urls;
            }
        }
        urls.insert(Value::Unknown);
        urls
    }
}
