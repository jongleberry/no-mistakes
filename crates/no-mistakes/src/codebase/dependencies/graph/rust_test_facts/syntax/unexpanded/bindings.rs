//! What a call gives the parameters of a macro, and how the body uses it.
use proc_macro2::{Group, TokenTree};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug)]
pub(in super::super::super) enum Bound {
    One(Vec<TokenTree>),
    /// One entry for each round of a `$(…)*`.
    Many(Vec<Bound>),
}

pub(in super::super::super) type Bindings = BTreeMap<String, Bound>;

/// One set of bindings for each time that code with these parameters is
/// repeated. `None` when one is not bound, or two do not repeat together.
pub(in super::super) fn rounds(names: &BTreeSet<String>, all: &Bindings) -> Option<Vec<Bindings>> {
    let Some(outer) = split(names, all)? else {
        return Some(vec![all.clone()]);
    };
    let mut found = Vec::new();
    for round in &outer {
        found.extend(rounds(names, round)?);
    }
    Some(found)
}

/// The rounds of the outermost repetition, or an inner `None` without one.
fn split(names: &BTreeSet<String>, all: &Bindings) -> Option<Option<Vec<Bindings>>> {
    let mut count = None;
    for name in names {
        if let Bound::Many(values) = all.get(name)? {
            if count.is_some_and(|count| count != values.len()) {
                return None;
            }
            count = Some(values.len());
        }
    }
    let Some(count) = count else {
        return Some(None);
    };
    let round = |at: usize| {
        let mut round = all.clone();
        for name in names {
            if let Some(Bound::Many(values)) = all.get(name) {
                round.insert(name.clone(), values[at].clone());
            }
        }
        round
    };
    Some(Some((0..count).map(round).collect()))
}

/// Each form that the arguments of a call in the body can take.
pub(super) fn transcripts(tokens: &[TokenTree], all: &Bindings) -> Option<Vec<Vec<TokenTree>>> {
    let mut names = BTreeSet::new();
    used(tokens, false, &mut names);
    let rounds = rounds(&names, all)?;
    let filled = rounds.iter().map(|round| transcribe(tokens, round));
    filled.collect()
}

/// The parameters in `tokens`. The ones in a `$(…)` repeat there.
fn used(tokens: &[TokenTree], repeated: bool, names: &mut BTreeSet<String>) {
    let mut before = None;
    for token in tokens {
        let parameter = before.is_some_and(|token| is(token, '$'));
        match token {
            TokenTree::Group(group) if repeated || !parameter => {
                let inner: Vec<_> = group.stream().into_iter().collect();
                used(&inner, repeated, names);
            }
            TokenTree::Ident(name) if parameter && name != "crate" => {
                names.insert(name.to_string());
            }
            _ => {}
        }
        before = Some(token);
    }
}

fn transcribe(mut tokens: &[TokenTree], all: &Bindings) -> Option<Vec<TokenTree>> {
    let mut found = Vec::new();
    while let Some(first) = tokens.first() {
        tokens = match tokens {
            [dollar, TokenTree::Ident(name), rest @ ..] if is(dollar, '$') => {
                match all.get(&name.to_string()) {
                    Some(Bound::One(value)) => found.extend(value.iter().cloned()),
                    None if name == "crate" => found.push(tokens[1].clone()),
                    _ => return None,
                }
                rest
            }
            [dollar, TokenTree::Group(body), rest @ ..] if is(dollar, '$') => {
                let (separator, _, rest) = repetition(rest)?;
                let body: Vec<_> = body.stream().into_iter().collect();
                let mut names = BTreeSet::new();
                used(&body, true, &mut names);
                for (at, round) in split(&names, all)??.iter().enumerate() {
                    if at > 0 {
                        found.extend(separator.iter().cloned());
                    }
                    found.extend(transcribe(&body, round)?);
                }
                rest
            }
            [TokenTree::Group(group), rest @ ..] => {
                let inner: Vec<_> = group.stream().into_iter().collect();
                let inner = transcribe(&inner, all)?.into_iter().collect();
                found.push(Group::new(group.delimiter(), inner).into());
                rest
            }
            [_, rest @ ..] => {
                found.push(first.clone());
                rest
            }
            [] => break,
        };
    }
    Some(found)
}

/// Splits what follows a `$(…)` into its separator, its operator and the rest.
pub(super) fn repetition(rest: &[TokenTree]) -> Option<(&[TokenTree], char, &[TokenTree])> {
    let at = rest.iter().take(3).position(|token| {
        let operators = ['*', '+', '?'];
        operators.iter().any(|operator| is(token, *operator))
    })?;
    let TokenTree::Punct(operator) = &rest[at] else {
        return None;
    };
    Some((&rest[..at], operator.as_char(), &rest[at + 1..]))
}

pub(super) fn is(token: &TokenTree, mark: char) -> bool {
    matches!(token, TokenTree::Punct(punct) if punct.as_char() == mark)
}
