//! The children that only the trait report follows, per component of one file.

use crate::codebase::ts_source::facts::react_analysis::component::RenderedChild;
use crate::react_traits::analyze::components::ComponentDef;
use crate::react_traits::analyze::same_file::SameFile;
use oxc_span::Span;
use std::collections::HashSet;

pub(super) struct Followed {
    /// Each child with the name it was written with.
    found: Vec<Vec<(String, RenderedChild)>>,
    /// The names that are bound inside each component. A use of one of them
    /// there is not the module-level declaration.
    bound: Vec<HashSet<String>>,
    calls: Vec<Vec<String>>,
    depth: usize,
    active: Vec<usize>,
}

impl Followed {
    pub(super) fn new(components: usize) -> Self {
        Self {
            found: vec![Vec::new(); components],
            bound: vec![HashSet::new(); components],
            calls: vec![Vec::new(); components],
            depth: 0,
            active: Vec::new(),
        }
    }

    pub(super) fn add(&mut self, components: &[usize], child: (String, RenderedChild)) {
        for &index in components {
            self.found[index].push(child.clone());
        }
    }

    pub(super) fn bind(&mut self, components: &[usize], name: &str) {
        for &index in components {
            self.bound[index].insert(name.to_string());
        }
    }

    pub(super) fn enter(
        &mut self,
        function: Span,
        spans: &[Span],
        hits: &mut super::FileTraitHits,
    ) {
        self.depth += 1;
        if self.depth == 1 {
            self.active.clear();
            self.active.extend(
                spans
                    .iter()
                    .enumerate()
                    .filter_map(|(index, span)| span.contains_inclusive(function).then_some(index)),
            );
        } else if self.depth == 2 {
            // Only the outermost nested callbacks, in source order, so ranges are disjoint.
            hits.nested.push(function);
        }
    }

    pub(super) fn leave(&mut self) {
        self.depth -= 1;
    }

    pub(super) fn call(&mut self, call: &oxc_ast::ast::CallExpression<'_>) {
        if self.depth != 1 {
            return;
        }
        if let oxc_ast::ast::Expression::Identifier(id) = call.callee.get_inner_expression() {
            for &index in &self.active {
                self.calls[index].push(id.name.to_string());
            }
        }
    }

    pub(super) fn helpers(&self, program: &oxc_ast::ast::Program<'_>) -> Vec<Vec<Span>> {
        let helpers = helpers::declarations(program);
        self.calls
            .iter()
            .zip(&self.bound)
            .map(|(calls, bound)| {
                calls
                    .iter()
                    .filter(|name| !bound.contains(*name))
                    .filter_map(|name| helpers.get(name).copied())
                    .collect()
            })
            .collect()
    }

    pub(super) fn finish(
        self,
        defs: &[ComponentDef],
        same_file: &SameFile<'_>,
    ) -> Vec<Vec<RenderedChild>> {
        defs.iter()
            .zip(self.found.into_iter().zip(self.bound))
            .map(|(def, (mut found, bound))| {
                found.extend(same_file.stands_for(def.span));
                found
                    .into_iter()
                    .filter(|(written, _)| !bound.contains(written))
                    .map(|(_, child)| child)
                    .collect()
            })
            .collect()
    }
}

mod helpers;
