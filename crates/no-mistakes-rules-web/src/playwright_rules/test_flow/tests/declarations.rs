// no-mistakes-disable-file test-correspondence: child module of test_flow/tests.rs
use super::run_flow_fixture;
use no_mistakes_core::{ast, config::v2::load_v2_config};
use oxc_ast::ast::{CallExpression, Expression};
use oxc_ast_visit::{walk, Visit};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

#[derive(Default)]
struct Calls {
    names: BTreeSet<String>,
    ends: BTreeMap<usize, usize>,
    lines: Vec<usize>,
}

impl<'a> Visit<'a> for Calls {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let name = match call.callee.get_inner_expression() {
            Expression::Identifier(id) => Some(id.name),
            Expression::StaticMemberExpression(member) => Some(member.property.name),
            _ => None,
        };
        if let Some(name) = name {
            self.names.insert(name.to_string());
        }
        let line = |offset: u32| 1 + self.lines.partition_point(|&i| i < offset as usize);
        self.ends
            .entry(line(call.span.start))
            .or_insert(line(call.span.end));
        walk::walk_call_expression(self, call);
    }
}

fn fixture_calls(root: &Path) -> (Vec<String>, BTreeMap<String, BTreeMap<usize, usize>>) {
    let mut calls = Calls::default();
    let mut spans = BTreeMap::new();
    let files = no_mistakes_core::codebase::ts_source::VisiblePathSnapshot::new(root);
    for path in files.paths_for(root).iter() {
        let Ok(kind) = ast::source_type(path) else {
            continue;
        };
        let source = fs::read_to_string(path).unwrap();
        let allocator = oxc_allocator::Allocator::default();
        let parsed = ast::parse(path, &allocator, &source, kind);
        calls.lines = source.match_indices('\n').map(|(i, _)| i).collect();
        calls.visit_program(&parsed.program);
        let key = path
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        spans.insert(key, std::mem::take(&mut calls.ends));
    }
    calls.names.remove("goto");
    calls.names.extend(["page.goto".into(), "goto[1]".into()]);
    (calls.names.into_iter().collect(), spans)
}

fn key(root: &Path, file: &Option<String>, message: &str) -> (String, usize) {
    let path = Path::new(file.as_deref().unwrap_or_default());
    let line = message
        .strip_prefix("test on line ")
        .and_then(|s| s.split_once(':'))
        .and_then(|(n, _)| n.parse().ok())
        .unwrap_or(0);
    (
        path.strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/"),
        line,
    )
}

#[test]
fn navigation_declarations_preserve_completed_tests() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-test-flow")
        .canonicalize()
        .unwrap();
    let mut tested = 0;
    for dir in fs::read_dir(fixtures).unwrap() {
        let root = dir.unwrap().path();
        if !root.is_dir() {
            continue;
        }
        let (names, spans) = fixture_calls(&root);
        // The prepared check encodes suppressed incomplete reports as findings
        // for the suppression accounting pass. Compare visible output.
        let sources = no_mistakes_core::codebase::ts_source::VisiblePathSnapshot::new(&root)
            .source_store_for(&root);
        let visible = |f: &no_mistakes_core::codebase::rules::RuleFinding| {
            sources
                .suppressions_for_path(&root.join(&f.file))
                .and_then(|idx| idx.matching(super::super::RULE_ID, Some(f.line as u32), true))
                .is_none()
        };
        for entry in fs::read_dir(&root).unwrap() {
            let path = entry.unwrap().path();
            if !path.extension().is_some_and(|s| s == "yml") {
                continue;
            }
            // The renderer also has a standalone banned-paths configuration.
            if !fs::read_to_string(&path)
                .unwrap()
                .contains(super::super::RULE_ID)
            {
                continue;
            }
            let mut config = load_v2_config(&root, Some(&path)).unwrap();
            config.rules.retain(|r| r.rule == super::super::RULE_ID);
            if config.rules.is_empty() {
                continue;
            }
            config.tests.playwright.navigation_helpers.clear();
            let mut declared = config.clone();
            declared
                .tests
                .playwright
                .navigation_helpers
                .clone_from(&names);
            // Some fixtures deliberately fail project discovery before evaluation.
            let prepare = |settings| {
                crate::playwright_rules::prepare(&root, None, settings)
                    .map(|p| p.is_some())
                    .map_err(|e| e.to_string())
            };
            let original = prepare(&config);
            assert_eq!(original, prepare(&declared), "{path:?}");
            if original != Ok(true) {
                continue;
            }
            let (before, unknown) = run_flow_fixture(&root, &config);
            let incomplete: BTreeSet<_> = unknown
                .iter()
                .map(|(file, msg)| key(&root, file, msg))
                .collect();
            let (mut after, remaining) = run_flow_fixture(&root, &declared);
            after.retain(visible);
            for finding in before.into_iter().filter(visible) {
                let i = after
                    .iter()
                    .position(|f| *f == finding)
                    .unwrap_or_else(|| panic!("lost {finding:?} in {path:?}"));
                after.remove(i);
            }
            for (file, msg) in remaining {
                assert!(
                    incomplete.contains(&key(&root, &file, &msg)),
                    "new incomplete in {path:?} {file:?} {msg}"
                );
            }
            for finding in after {
                assert!(
                    incomplete.iter().any(|(file, start)| {
                        file == &finding.file
                            && spans[file]
                                .get(start)
                                .is_some_and(|end| (*start..=*end).contains(&finding.line))
                    }),
                    "changed completed test in {path:?} {finding:?}"
                );
            }
            tested += 1;
        }
    }
    assert!(
        tested >= 40,
        "only exercised {tested} fixture configurations"
    );
}
