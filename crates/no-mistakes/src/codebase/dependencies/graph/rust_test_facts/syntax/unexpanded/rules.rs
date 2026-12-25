//! Which rule of a `macro_rules!` a call takes, and what each parameter gets.
//! What cannot be told is `Unsure`, never a guess.
use super::bindings::{is, repetition, Bindings, Bound};
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use std::collections::BTreeSet;
use syn::parse::{Parse, ParseStream, Parser};

#[derive(Debug, PartialEq)]
pub(super) enum Miss {
    No,
    Unsure,
}

/// The matcher and the body of each rule, or `None` for another kind of macro.
pub(super) fn rules(definition: TokenStream) -> Option<Vec<(TokenStream, TokenStream)>> {
    let tokens: Vec<_> = definition.into_iter().collect();
    let mut rest = tokens.as_slice();
    let mut found = Vec::new();
    while let [TokenTree::Group(matcher), TokenTree::Punct(equals), TokenTree::Punct(arrow), TokenTree::Group(body), after @ ..] =
        rest
    {
        if equals.as_char() != '=' || arrow.as_char() != '>' {
            return None;
        }
        found.push((matcher.stream(), body.stream()));
        rest = match after {
            [TokenTree::Punct(end), after @ ..] if end.as_char() == ';' => after,
            _ => after,
        };
    }
    (rest.is_empty() && !found.is_empty()).then_some(found)
}

pub(super) fn fit(matcher: &[TokenTree], call: &[TokenTree]) -> Result<Bindings, Miss> {
    let mut rest = call;
    let mut found = Bindings::default();
    walk(matcher, &mut rest, &mut found)?;
    match rest {
        [] => Ok(found),
        [first, ..] if is(first, '$') => Err(Miss::Unsure),
        _ => Err(Miss::No),
    }
}

fn walk(
    mut matcher: &[TokenTree],
    input: &mut &[TokenTree],
    found: &mut Bindings,
) -> Result<(), Miss> {
    loop {
        matcher = match matcher {
            [] => return Ok(()),
            [dollar, TokenTree::Group(body), rest @ ..] if is(dollar, '$') => {
                let (separator, operator, rest) = repetition(rest).ok_or(Miss::Unsure)?;
                let body: Vec<_> = body.stream().into_iter().collect();
                repeat(&body, separator, operator, input, found)?;
                rest
            }
            [dollar, TokenTree::Ident(name), colon, TokenTree::Ident(kind), rest @ ..]
                if is(dollar, '$') && is(colon, ':') =>
            {
                let (taken, after) = input.split_at(fragment(&kind.to_string(), input)?);
                found.insert(name.to_string(), Bound::One(taken.to_vec()));
                *input = after;
                rest
            }
            [token, rest @ ..] => {
                literal(token, input, found)?;
                rest
            }
        };
    }
}

fn repeat(
    body: &[TokenTree],
    separator: &[TokenTree],
    operator: char,
    input: &mut &[TokenTree],
    found: &mut Bindings,
) -> Result<(), Miss> {
    let mut each = Vec::new();
    while operator != '?' || each.is_empty() {
        let mut probe = *input;
        let mut one = Bindings::default();
        let separator = if each.is_empty() { &[] } else { separator };
        let fits =
            walk(separator, &mut probe, &mut one).and_then(|()| walk(body, &mut probe, &mut one));
        match fits {
            Ok(()) if probe.len() < input.len() => *input = probe,
            Err(Miss::Unsure) => return Err(Miss::Unsure),
            _ => break,
        }
        each.push(one);
    }
    if operator == '+' && each.is_empty() {
        return Err(Miss::No);
    }
    let mut names = BTreeSet::new();
    parameters(body, &mut names);
    for name in names {
        let values = each.iter_mut().filter_map(|one| one.remove(&name));
        let values = values.collect();
        found.insert(name, Bound::Many(values));
    }
    Ok(())
}

fn parameters(matcher: &[TokenTree], names: &mut BTreeSet<String>) {
    for (at, token) in matcher.iter().enumerate() {
        match (token, matcher.get(at + 1)) {
            (TokenTree::Group(group), _) => {
                parameters(&group.stream().into_iter().collect::<Vec<_>>(), names);
            }
            (dollar, Some(TokenTree::Ident(name))) if is(dollar, '$') => {
                names.insert(name.to_string());
            }
            _ => {}
        }
    }
}

/// A token that the call has to repeat as it is.
fn literal(token: &TokenTree, input: &mut &[TokenTree], found: &mut Bindings) -> Result<(), Miss> {
    let [first, after @ ..] = *input else {
        return Err(Miss::No);
    };
    if is(first, '$') || is(token, '$') {
        return Err(Miss::Unsure);
    }
    match (token, first) {
        (TokenTree::Group(wanted), TokenTree::Group(given)) => {
            if wanted.delimiter() != given.delimiter() {
                return Err(Miss::No);
            }
            let [wanted, given] =
                [wanted, given].map(|group| group.stream().into_iter().collect::<Vec<_>>());
            for (name, bound) in fit(&wanted, &given)? {
                found.insert(name, bound);
            }
        }
        _ if token.to_string() == first.to_string() => {}
        _ => return Err(Miss::No),
    }
    *input = after;
    Ok(())
}

/// How many tokens a parameter of this kind takes.
fn fragment(kind: &str, input: &[TokenTree]) -> Result<usize, Miss> {
    let taken = match (kind, input) {
        ("vis", []) => Some(0),
        (_, []) => None,
        (_, [first, ..]) if is(first, '$') => return Err(Miss::Unsure),
        ("tt", _) => Some(1),
        ("ident", [TokenTree::Ident(name), ..]) => (name != "_").then_some(1),
        ("literal", [TokenTree::Literal(_), ..]) => Some(1),
        ("literal", [TokenTree::Ident(name), ..]) => {
            (name == "true" || name == "false").then_some(1)
        }
        ("literal", [minus, TokenTree::Literal(_), ..]) => is(minus, '-').then_some(2),
        ("block", [TokenTree::Group(group), ..]) => {
            (group.delimiter() == Delimiter::Brace).then_some(1)
        }
        ("ident" | "literal" | "block", _) => None,
        ("expr", _) => return parsed::<syn::Expr>(input),
        ("ty", _) => return parsed::<syn::Type>(input),
        ("path", _) => return parsed::<syn::Path>(input),
        ("meta", _) => return parsed::<syn::Meta>(input),
        ("vis", _) => return parsed::<syn::Visibility>(input),
        _ => return Err(Miss::Unsure),
    };
    taken.ok_or(Miss::No)
}

/// `rustc` gives up when such a parameter does not parse, and another edition
/// can read it differently, so that is no reason to try the next rule.
fn parsed<T: Parse>(input: &[TokenTree]) -> Result<usize, Miss> {
    let rest = |stream: ParseStream<'_>| {
        stream.parse::<T>()?;
        stream.parse::<TokenStream>()
    };
    let rest = rest.parse2(input.iter().cloned().collect());
    let rest = rest.map_err(|_| Miss::Unsure)?;
    Ok(input.len().saturating_sub(rest.into_iter().count()))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
