use crate::facts::selectors::{PlaywrightSelector, SelectorMatcher};
use crate::facts::static_exports::StaticExportValues;
use crate::selectors::call_shapes::callee_is_static_member_named;
use crate::selectors::values::{resolve, resolve_deferred_import, FileValues, ImportSource};
use no_mistakes_ts_analysis::playwright_selectors::Certainty;
use no_mistakes_ts_facts::fx::{FxHashMap, PathSet};
use oxc_ast::{
    ast::{Expression, Program},
    AstKind,
};
use oxc_semantic::Semantic;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

/// Share binding-aware reads across all project variants of one spec.
#[derive(Default)]
pub struct PreparedIds(FxHashMap<oxc_span::Span, Id>);

pub(super) struct Id(String);

impl PreparedIds {
    pub fn collect<'a>(
        path: &'a Path,
        program: &'a Program<'a>,
        semantic: &'a Semantic<'a>,
        visible: &PathSet,
    ) -> Self {
        let file = FileValues::with_prepared(path, program, Some(semantic));
        let imports = ImportSource {
            file: path,
            visible_files: Some(visible),
            sources: None,
            exports: None,
            defer: true,
        };
        let mut ids = Self::default();
        for node in semantic.nodes().iter() {
            let AstKind::CallExpression(call) = node.kind() else {
                continue;
            };
            if !callee_is_static_member_named(&call.callee, "getByTestId") {
                continue;
            }
            let Some(arg @ (Expression::Identifier(_) | Expression::StaticMemberExpression(_))) =
                call.arguments.first().and_then(|arg| arg.as_expression())
            else {
                continue;
            };
            file.track_map_writes(visible);
            let values = resolve(&file, arg, &imports, "");
            if let [value] = values.as_slice() {
                if value.certainty == Certainty::Sure && !value.conditional {
                    ids.0.insert(call.span, Id(value.text.clone()));
                }
            }
        }
        ids
    }

    pub(super) fn get(&self, span: oxc_span::Span) -> Option<&Id> {
        self.0.get(&span)
    }

    /// Only proven values enter the selector inventory.
    pub fn finish(
        selector: &mut PlaywrightSelector,
        exports: &HashMap<PathBuf, StaticExportValues>,
    ) -> bool {
        let SelectorMatcher::Exact(text) = &mut selector.matcher else {
            return false;
        };
        if let Some(found) = resolve_deferred_import(text, exports) {
            let [value] = found.values.as_slice() else {
                return false;
            };
            if value.certainty != Certainty::Sure || value.conditional {
                return false;
            }
            text.clone_from(&value.text);
        }
        selector.selector = format!("getByTestId({text})");
        true
    }
}

impl Id {
    pub(super) fn selector(&self, attribute: &str) -> PlaywrightSelector {
        PlaywrightSelector::for_test(attribute, "", SelectorMatcher::Exact(self.0.clone()))
    }
}
