//! Bounded expansion of conditional call-site values.

use super::{run_with_lists, Callees, Outcome, MAX_EMBEDDED_SQL_VARIANTS};
use crate::embedded::helpers::program::{Lists, Program};
use crate::embedded::helpers::SiteArg;
use std::path::Path as FsPath;

pub(super) fn present(args: &[SiteArg]) -> bool {
    args.iter().any(present_in)
}

fn present_in(arg: &SiteArg) -> bool {
    match arg {
        SiteArg::Choice(_) => true,
        SiteArg::Array(items) => items.iter().any(present_in),
        SiteArg::Object(props) | SiteArg::OpenObject(props) => {
            props.iter().any(|(_, value)| present_in(value))
        }
        _ => false,
    }
}

pub(super) fn run<'a>(
    program: &'a Program,
    args: &[SiteArg],
    stamp: Option<&FsPath>,
    callees: &'a mut dyn Callees,
    strict: bool,
    lists: &'a Lists,
) -> Option<Vec<Outcome>> {
    let combinations = expand_args(args)?;
    let mut outcomes = Vec::new();
    for combination in combinations {
        let found = run_with_lists(program, &combination, stamp, &mut *callees, strict, lists)?;
        for outcome in found {
            if !outcomes.contains(&outcome) {
                outcomes.push(outcome);
            }
        }
        if crate::embedded::forms_limit::over(outcomes.len(), MAX_EMBEDDED_SQL_VARIANTS) {
            return None;
        }
    }
    Some(outcomes)
}

fn expand_args(args: &[SiteArg]) -> Option<Vec<Vec<SiteArg>>> {
    let count = args
        .iter()
        .fold(1usize, |count, arg| count.saturating_mul(width(arg)));
    if crate::embedded::forms_limit::over(count, MAX_EMBEDDED_SQL_VARIANTS) {
        return None;
    }
    let mut out = vec![Vec::new()];
    for arg in args {
        let choices = expand_arg(arg);
        let mut next = Vec::new();
        for prefix in &out {
            for choice in &choices {
                let mut args = prefix.clone();
                args.push(choice.clone());
                if !next.contains(&args) {
                    next.push(args);
                }
            }
        }
        out = next;
    }
    Some(out)
}

fn width(arg: &SiteArg) -> usize {
    match arg {
        SiteArg::Choice(options) => options
            .iter()
            .fold(0usize, |count, option| count.saturating_add(width(option))),
        SiteArg::Array(items) => items
            .iter()
            .fold(1usize, |count, item| count.saturating_mul(width(item))),
        SiteArg::Object(props) | SiteArg::OpenObject(props) => {
            props.iter().fold(1usize, |count, (_, value)| {
                count.saturating_mul(width(value))
            })
        }
        _ => 1,
    }
}

fn expand_arg(arg: &SiteArg) -> Vec<SiteArg> {
    match arg {
        SiteArg::Choice(options) => {
            let mut out = Vec::new();
            for option in options {
                for expanded in expand_arg(option) {
                    if !out.contains(&expanded) {
                        out.push(expanded);
                    }
                }
            }
            out
        }
        SiteArg::Object(props) => expand_props(props)
            .into_iter()
            .map(SiteArg::Object)
            .collect(),
        SiteArg::OpenObject(props) => expand_props(props)
            .into_iter()
            .map(SiteArg::OpenObject)
            .collect(),
        SiteArg::Array(items) => expand_items(items)
            .into_iter()
            .map(SiteArg::Array)
            .collect(),
        _ => vec![arg.clone()],
    }
}

fn expand_props(props: &[(String, SiteArg)]) -> Vec<Vec<(String, SiteArg)>> {
    let choices = props
        .iter()
        .map(|(key, value)| (key.clone(), expand_arg(value)))
        .collect::<Vec<_>>();
    let mut out = vec![Vec::new()];
    for (key, values) in choices {
        let mut next = Vec::new();
        for prefix in &out {
            for value in &values {
                let mut props = prefix.clone();
                props.push((key.clone(), value.clone()));
                next.push(props);
            }
        }
        out = next;
    }
    out
}

fn expand_items(items: &[SiteArg]) -> Vec<Vec<SiteArg>> {
    let choices = items.iter().map(expand_arg).collect::<Vec<_>>();
    let mut out = vec![Vec::new()];
    for values in choices {
        let mut next = Vec::new();
        for prefix in &out {
            for value in &values {
                let mut items = prefix.clone();
                items.push(value.clone());
                next.push(items);
            }
        }
        out = next;
    }
    out
}

#[cfg(test)]
#[path = "choice_tests.rs"]
mod tests;
