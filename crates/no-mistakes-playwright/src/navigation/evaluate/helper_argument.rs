use super::expressions::UNREADABLE_PART;
use super::navigations::uses_project_page;
use super::playwright::is_page;
use super::{Arguments, Evaluator, Site, Value, Values};
use crate::navigation::ir::{Expr, List};
use crate::playwright_urls::callee::{destination_slot, is_candidate_url, Destination};
use crate::playwright_urls::callee::{navigation_helper, search_targets, NavigationHelper};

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
        let all = self.list(site.0, inputs);
        let values = match destination_slot(destination, page, all.len()) {
            Destination::Slot(index) => {
                let absent = all
                    .get(index)
                    .is_none_or(|id| matches!(self.expression(site.0, *id), Expr::Undefined));
                if absent && (destination.is_none() || !arguments.missing.contains(Value::Unknown))
                {
                    self.navigations.remove(&site);
                    return;
                }
                arguments.get(index)
            }
            Destination::Search(start) => self.helper_urls(arguments, start),
            Destination::Missing => {
                self.navigations.remove(&site);
                return;
            }
        };
        self.navigations.insert(site, (values, page));
    }

    fn helper_urls(&self, arguments: &Arguments, start: usize) -> Values {
        let mut urls = Values::default();
        let slots = arguments
            .given
            .iter()
            .skip(start)
            .chain([&arguments.missing]);
        let certain = search_targets(
            slots.map(|slot| slot.iter().map(move |value| (slot, value))),
            |(slot, value)| {
                if is_unreadable(slot, value, &self.texts) {
                    return None;
                }
                Some(matches!(value, Value::Text(id) if is_candidate_url(&self.texts[id as usize])))
            },
            |(_, value)| {
                urls.insert(value);
            },
        );
        if !certain {
            urls.insert(Value::Unknown);
        }
        urls
    }
}
