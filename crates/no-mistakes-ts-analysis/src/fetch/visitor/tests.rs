use super::*;
use crate::fetch::helpers::HttpClientHelper;
use oxc_ast_visit::Visit;
use std::collections::HashSet;
use std::path::Path;

#[test]
fn function_declarations_shadow_global_fetch() {
    let source = "function fetch() {}\nfetch('/api/hidden');";
    no_mistakes_ts_facts::ast::with_program(Path::new("fixture.ts"), source, |program, source| {
        let mut visitor = FetchVisitor::new(source, "fixture.ts", false, false);
        visitor.visit_program(program);
        assert!(visitor.fetches.is_empty());
    })
    .unwrap();
}

#[test]
fn mark_identifier_shadowed_marks_fetch_shadowed() {
    let mut visitor = FetchVisitor::new("", "fixture.ts", false, false);
    assert!(!visitor.is_fetch_shadowed());

    visitor.mark_identifier_shadowed("fetch");
    assert!(visitor.is_fetch_shadowed());
}

#[test]
fn is_fetch_shadowed_respects_scope_stack() {
    let mut visitor = FetchVisitor::new("", "fixture.ts", false, false);

    // Initially, fetch is not shadowed
    assert!(!visitor.is_fetch_shadowed());

    // Shadowing another identifier should not affect fetch tracking
    visitor.mark_identifier_shadowed("not_fetch");
    assert!(!visitor.is_fetch_shadowed());

    // Enter a new scope
    visitor.enter_fetch_scope(true);
    assert!(!visitor.is_fetch_shadowed());

    // Shadow fetch in the inner scope
    visitor.mark_fetch_shadowed();
    assert!(visitor.is_fetch_shadowed());

    // Enter another scope, fetch is still shadowed because of the outer scope
    visitor.enter_fetch_scope(false);
    assert!(visitor.is_fetch_shadowed());

    // Leave the innermost scope, fetch is still shadowed
    visitor.leave_fetch_scope();
    assert!(visitor.is_fetch_shadowed());

    // Leave the scope where fetch was shadowed, now it's no longer shadowed
    visitor.leave_fetch_scope();
    assert!(!visitor.is_fetch_shadowed());
    assert_eq!(visitor.fetch_scope_stack.len(), 1);
}

#[test]
fn anonymous_default_function_declaration_keeps_fetch_visible_inside_body() {
    let source = "export default function() { fetch('/api/visible'); }";
    no_mistakes_ts_facts::ast::with_program(Path::new("fixture.ts"), source, |program, source| {
        let mut visitor = FetchVisitor::new(source, "fixture.ts", false, false);
        visitor.visit_program(program);
        assert_eq!(visitor.fetches.len(), 1);
    })
    .unwrap();
}

/// Symbol ids exist only after semantic analysis. The owner recorded for a
/// fetch is that binding, so these tests build it before walking.
fn fetch_owner_names(source: &str, helpers_only: bool) -> Vec<Option<String>> {
    no_mistakes_ts_facts::ast::with_program(Path::new("fixture.ts"), source, |program, source| {
        let built = oxc_semantic::SemanticBuilder::new().build(program);
        let mut visitor = FetchVisitor::new(source, "fixture.ts", false, false);
        visitor.helpers_only = helpers_only;
        // A helpers-only walk records configured client calls, not `fetch`.
        if helpers_only {
            let helpers = [HttpClientHelper {
                module: "./client".into(),
                export: "serverApi".into(),
                method: "get".into(),
                function: false,
                method_argument: None,
                url_argument: 0,
            }];
            visitor.configure_helpers_with_scoping(program, &helpers, built.semantic.scoping());
        }
        visitor.visit_program(program);
        visitor
            .fetch_outer_functions
            .iter()
            .map(|owner| owner.as_ref().map(|(name, _)| name.clone()))
            .collect()
    })
    .unwrap()
}

#[test]
fn wrapped_call_does_not_rename_a_fetch_outside_helper_ownership() {
    let names = fetch_owner_names(
        "\
export const getNews = cache(async () => fetch('/v1/news'));
export const getWrapped = withLog(async () => fetch('/v1/wrapped'));
export const getCast = (cache(async () => fetch('/v1/cast')) as Loader);
export const getSatisfies = (async () => fetch('/v1/satisfies')) satisfies Loader;
export function Page() {
  const rows = ids.map(async () => fetch('/v1/rows'));
  return rows;
}
",
        false,
    );
    assert_eq!(names, [None, None, None, None, Some("Page".to_string()),]);
}

#[test]
fn helper_ownership_names_only_a_call_that_defers_its_argument() {
    let names = fetch_owner_names(
        "\
import { serverApi } from './client';
import { cache } from 'react';
import { unstable_cache } from 'next/cache';
import React from 'react';
function defer(fn) { return () => fn(); }
function withLog(fn) { return fn(); }
export const getNews = cache(async () => serverApi.get('/v1/news'));
export const getDeferred = defer(async () => serverApi.get('/v1/deferred'));
export const getWrapped = withLog(async () => serverApi.get('/v1/wrapped'));
export const getParen = (cache)(async () => serverApi.get('/v1/paren'));
export const getNext = unstable_cache(async () => serverApi.get('/v1/next'));
export const getReact = React.cache(async () => serverApi.get('/v1/react'));
export const stopSync = store.subscribe(async () => serverApi.get('/v1/sync'));
const IDS = ['one'];
export const listed = IDS.map(async () => serverApi.get('/v1/live'));
export const later = Promise.resolve().then(async () => serverApi.get('/v1/later'));
export const ticking = setInterval(async () => serverApi.get('/v1/tick'));
",
        true,
    );
    assert_eq!(
        names,
        [
            Some("getNews".to_string()),
            Some("getDeferred".to_string()),
            None,
            Some("getParen".to_string()),
            Some("getNext".to_string()),
            Some("getReact".to_string()),
            None,
            None,
            None,
            None,
        ]
    );
}

#[test]
fn a_returned_function_that_calls_the_argument_names_the_export() {
    let names = fetch_owner_names(
        "\
import { serverApi } from './client';
function block(fn) { return () => { fn(); }; }
function awaited(fn) { return async (...a) => { await fn(...a); }; }
function named(fn) { return function () { return fn(); }; }
function spaced(fn) { return () => { ; return fn(); }; }
function ident(fn) { return () => fn; }
function blank(fn) { ; return fn; }
const pass = (fn) => fn;
const passBlock = (fn) => { return fn; };
function defaulted(fn = noop) { return fn; }
function patterned({ fn }) { return fn; }
function extra(fn) { return () => { const x = 1; return fn(); }; }
function unused(fn) { return () => { return 1; }; }
function empty(fn) { return () => {}; }
function other(fn) { return () => { return fn.prop; }; }
function called(fn) { return () => { other(); }; }
export const getBlock = block(async () => serverApi.get('/v1/block'));
export const getAwaited = awaited(async () => serverApi.get('/v1/awaited'));
export const getNamed = named(async () => serverApi.get('/v1/named'));
export const getSpaced = spaced(async () => serverApi.get('/v1/spaced'));
export const getIdent = ident(async () => serverApi.get('/v1/ident'));
export const getBlank = blank(async () => serverApi.get('/v1/blank'));
export const getPass = pass(async () => serverApi.get('/v1/pass'));
export const getPassBlock = passBlock(async () => serverApi.get('/v1/pass-block'));
export const getDefaulted = defaulted(async () => serverApi.get('/v1/defaulted'));
export const getPatterned = patterned(async () => serverApi.get('/v1/patterned'));
export const getExtra = extra(async () => serverApi.get('/v1/extra'));
export const getUnused = unused(async () => serverApi.get('/v1/unused'));
export const getEmpty = empty(async () => serverApi.get('/v1/empty'));
export const getOther = other(async () => serverApi.get('/v1/other'));
export const getCalled = called(async () => serverApi.get('/v1/called'));
",
        true,
    );
    assert_eq!(
        names,
        [
            Some("getBlock".to_string()),
            Some("getAwaited".to_string()),
            Some("getNamed".to_string()),
            Some("getSpaced".to_string()),
            Some("getIdent".to_string()),
            Some("getBlank".to_string()),
            Some("getPass".to_string()),
            Some("getPassBlock".to_string()),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ]
    );
}

#[test]
fn member_call_does_not_name_the_export() {
    // `store.subscribe` runs or keeps the function when the module loads.
    // Without a React import, `(cache)(fn)` is not known to defer either.
    let names = fetch_owner_names(
        "\
import { serverApi } from './client';
export const stopSync = store.subscribe(async () => serverApi.get('/v1/sync'));
export const getParen = (cache)(async () => serverApi.get('/v1/paren'));
",
        true,
    );
    assert_eq!(names, [None, None]);
}

#[test]
fn shared_or_nested_wrapper_does_not_name_the_export() {
    let names = fetch_owner_names(
        "\
import { serverApi } from './client';
const loadShared = async () => serverApi.get('/v1/shared');
export const getAlpha = cache(loadShared);
export const getNested = cache(memo(async () => serverApi.get('/v1/nested')));
",
        true,
    );
    assert_eq!(names, [Some("loadShared".to_string()), None]);
}

#[test]
fn fetch_call_uses_its_actual_one_based_source_line() {
    let source = "export default async function Fetcher() {\n  // directive\n  await fetch('/api/visible');\n}";
    no_mistakes_ts_facts::ast::with_program(Path::new("fixture.ts"), source, |program, source| {
        let mut visitor = FetchVisitor::new(source, "fixture.ts", false, false);
        visitor.visit_program(program);
        assert_eq!(visitor.fetches.len(), 1);
        assert_eq!(visitor.fetches[0].line, 3);
    })
    .unwrap();
}

#[test]
fn namespace_import_is_tracked_as_shadowed() {
    let source = "import * as Fetcher from './fetcher';\nFetcher.fetch('/api/hidden');";
    no_mistakes_ts_facts::ast::with_program(Path::new("fixture.ts"), source, |program, source| {
        let mut visitor = FetchVisitor::new(source, "fixture.ts", false, false);
        visitor.visit_program(program);
        // The namespace import shadows the identifier 'Fetcher'
        assert!(visitor.fetch_scope_stack[0]
            .shadowed_identifiers
            .contains("Fetcher"));
    })
    .unwrap();
}

#[test]
fn fetch_call_outside_component_span_is_excluded() {
    // Set a component_span that doesn't include the fetch call position.
    // The fetch call "fetch('/api/outside')" starts at a position after the span.
    let source = "fetch('/api/outside');";
    no_mistakes_ts_facts::ast::with_program(Path::new("fixture.ts"), source, |program, source| {
        let mut visitor = FetchVisitor::new(source, "fixture.ts", false, false);
        // Set component_span to [0, 0) — zero-length span so the fetch is outside it
        visitor.component_span = Some(oxc_span::Span::new(0, 0));
        visitor.visit_program(program);
        assert!(
            visitor.fetches.is_empty(),
            "fetch outside component span should be excluded"
        );
    })
    .unwrap();
}

#[test]
fn fetch_call_before_component_span_is_excluded() {
    let source = "fetch('/api/before');";
    no_mistakes_ts_facts::ast::with_program(Path::new("fixture.ts"), source, |program, source| {
        let mut visitor = FetchVisitor::new(source, "fixture.ts", false, false);
        visitor.component_span = Some(oxc_span::Span::new(100, 120));
        visitor.visit_program(program);
        assert!(visitor.fetches.is_empty());
    })
    .unwrap();
}

#[test]
fn mark_identifier_shadowed_in_var_scope_falls_back_when_no_var_scope_exists() {
    let mut visitor = FetchVisitor::new("", "fixture.ts", false, false);
    // Replace the base scope (which has tracks_var_bindings=true) with one that has false.
    // This exercises the fallback path at the end of mark_identifier_shadowed_in_var_scope.
    visitor.fetch_scope_stack = vec![FetchScope {
        shadowed_identifiers: HashSet::new(),
        tracks_var_bindings: false,
    }];
    visitor.mark_identifier_shadowed_in_var_scope("fetch");
    assert!(visitor
        .fetch_scope_stack
        .last()
        .unwrap()
        .shadowed_identifiers
        .contains("fetch"));
}

#[test]
fn shadow_markers_ignore_empty_scope_stack() {
    let mut visitor = FetchVisitor::new("", "fixture.ts", false, false);
    visitor.fetch_scope_stack.clear();

    visitor.mark_identifier_shadowed("fetch");
    visitor.mark_fetch_shadowed();
    visitor.mark_identifier_shadowed_in_var_scope("fetch");

    assert!(visitor.fetch_scope_stack.is_empty());
    assert!(!visitor.is_fetch_shadowed());
}
