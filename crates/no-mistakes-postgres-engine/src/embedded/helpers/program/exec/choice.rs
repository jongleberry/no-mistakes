//! Bounded expansion of conditional call-site values.

use super::{run_with_lists, Callees, Outcome, MAX_EMBEDDED_SQL_VARIANTS};
use crate::embedded::helpers::dag::{Container, Memo};
use crate::embedded::helpers::program::{Lists, Program};
use crate::embedded::helpers::SiteArg;
use std::path::Path as FsPath;

pub(super) fn present(args: &[SiteArg]) -> bool {
    args.iter().any(SiteArg::holds_choice)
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
    let mut widths = Memo::default();
    let count = args.iter().fold(1usize, |count, arg| {
        count.saturating_mul(width(arg, &mut widths))
    });
    if crate::embedded::forms_limit::over(count, MAX_EMBEDDED_SQL_VARIANTS) {
        return None;
    }
    let mut seen = Memo::default();
    let mut out = vec![Vec::new()];
    for arg in args {
        let choices = expand_arg(arg, &mut seen);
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

fn width(arg: &SiteArg, seen: &mut Memo<usize>) -> usize {
    arg.memo(seen, |seen| match arg {
        SiteArg::Choice(options) => options.iter().fold(0usize, |count, option| {
            count.saturating_add(width(option, seen))
        }),
        SiteArg::Array(items) => items.iter().fold(1usize, |count, item| {
            count.saturating_mul(width(item, seen))
        }),
        SiteArg::Object(props) | SiteArg::OpenObject(props) => {
            props.iter().fold(1usize, |count, (_, value)| {
                count.saturating_mul(width(value, seen))
            })
        }
        _ => 1,
    })
}

fn expand_arg(arg: &SiteArg, seen: &mut Memo<Vec<SiteArg>>) -> Vec<SiteArg> {
    arg.memo(seen, |seen| match arg {
        SiteArg::Choice(options) => {
            let mut out = Vec::new();
            for option in options.iter() {
                for expanded in expand_arg(option, seen) {
                    if !out.contains(&expanded) {
                        out.push(expanded);
                    }
                }
            }
            out
        }
        SiteArg::Object(props) => expand_props(props, seen)
            .into_iter()
            .map(|items| SiteArg::Object(items.into()))
            .collect(),
        SiteArg::OpenObject(props) => expand_props(props, seen)
            .into_iter()
            .map(|items| SiteArg::OpenObject(items.into()))
            .collect(),
        SiteArg::Array(items) => expand_items(items, seen)
            .into_iter()
            .map(|items| SiteArg::Array(items.into()))
            .collect(),
        _ => vec![arg.clone()],
    })
}

fn expand_props(
    props: &[(String, SiteArg)],
    seen: &mut Memo<Vec<SiteArg>>,
) -> Vec<Vec<(String, SiteArg)>> {
    let choices = props
        .iter()
        .map(|(key, value)| (key.clone(), expand_arg(value, seen)))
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

fn expand_items(items: &[SiteArg], seen: &mut Memo<Vec<SiteArg>>) -> Vec<Vec<SiteArg>> {
    let choices = items
        .iter()
        .map(|item| expand_arg(item, seen))
        .collect::<Vec<_>>();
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
