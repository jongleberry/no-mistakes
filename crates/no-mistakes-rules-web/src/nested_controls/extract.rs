mod bindings;
mod content;
mod definition;
mod escapes;
mod facts;
mod interactive;
mod lines;
mod loads;
mod messages;
mod module;
mod native;
mod parameters;
mod props;
mod render;
mod uses;
mod values;
mod visit;

use bindings::OwnChildren;
use oxc_ast::ast::{Expression, JSXAttribute, JSXAttributeValue, JSXChild, JSXExpression, Program};
use oxc_ast_visit::Visit;
use oxc_semantic::{Scoping, Semantic, SemanticBuilder};

use no_mistakes_core::fx::{FxHashMap, FxHashSet};

pub(crate) use facts::{Component, DynamicLoad, Export, FileControls, Item, Loaded, Target};
pub(crate) use interactive::{Interactive, UncertainInteractive};
pub(crate) use props::{Ancestor, Kind, Location, ReportMode, UnanalyzableReason};
pub(crate) use render::{Render, Supply};

struct Owner<'p, 'a> {
    name: String,
    own: OwnChildren<'p, 'a>,
}

struct Collector<'s, 'p, 'a> {
    scoping: &'s Scoping,
    primitives: FxHashSet<oxc_semantic::SymbolId>,
    arrays: FxHashSet<oxc_semantic::SymbolId>,
    fields: FxHashMap<oxc_semantic::SymbolId, FxHashSet<String>>,
    held: FxHashMap<oxc_semantic::SymbolId, Render>,
    ancestor: Option<Ancestor>,
    matches: Vec<(u32, Kind, ReportMode)>,
    facts: FileControls,
    owner: Option<Owner<'p, 'a>>,
    /// Where a reference is part of a form that is followed.
    followed: FxHashSet<u32>,
    /// `import()` / `require()` spans already recorded, with or without picked names.
    loaded_spans: FxHashSet<u32>,
    /// Inside an unsupported wrapper that itself sits inside a button or link.
    wrapped_in_control: bool,
    /// Guard against re-entering default `children` evaluation.
    checking_default: bool,
}

/// `semantic` is the shared pass's scope analysis, when it built one.
pub(super) fn collect(
    source: &str,
    program: &Program<'_>,
    semantic: Option<&Semantic<'_>>,
) -> FileControls {
    // Without JSX a file places no `children` and can only hand on what it
    // loads, so one that loads nothing needs no scope analysis or walk.
    if !program.source_type.is_jsx() && !source.contains("import") && !source.contains("require") {
        let mut facts = FileControls::default();
        let mut followed = FxHashSet::default();
        for statement in &program.body {
            module::read(statement, None, &mut facts, &mut followed);
        }
        return facts;
    }
    let built = semantic
        .is_none()
        .then(|| SemanticBuilder::new().build(program).semantic);
    let Some(semantic) = semantic.or(built.as_ref()) else {
        return FileControls::default();
    };
    let mut collector = Collector {
        scoping: semantic.scoping(),
        primitives: FxHashSet::default(),
        arrays: FxHashSet::default(),
        fields: FxHashMap::default(),
        held: FxHashMap::default(),
        ancestor: None,
        matches: Vec::new(),
        facts: FileControls::default(),
        owner: None,
        followed: FxHashSet::default(),
        loaded_spans: FxHashSet::default(),
        wrapped_in_control: false,
        checking_default: false,
    };
    for statement in &program.body {
        let definition = module::read(
            statement,
            Some(collector.scoping),
            &mut collector.facts,
            &mut collector.followed,
        );
        let body = definition.as_ref().map(|d| d.body);
        collector.owner = definition
            .filter(|found| {
                found.name == "default" || found.name.starts_with(|c: char| c.is_uppercase())
            })
            .map(|found| Owner {
                own: OwnChildren::of(found.params, found.body, collector.scoping),
                name: found.name,
            });
        collector.visit_statement(statement);
        if let (Some(owner), Some(body)) = (&collector.owner, body) {
            if collector
                .scoping
                .get_root_binding(owner.name.as_str().into())
                .is_some_and(|id| {
                    collector.scoping.symbol_is_mutated(id)
                        || !collector.scoping.symbol_redeclarations(id).is_empty()
                })
            {
                continue;
            }
            let output = collector.output(body);
            let default = owner
                .own
                .default_children
                .map(|(expr, _)| collector.render(expr, None));
            let component = collector
                .facts
                .components
                .entry(owner.name.clone())
                .or_default();
            component.output = Some(output);
            component.default = default;
        }
    }
    collector.finish(source)
}

impl<'a> Collector<'_, '_, 'a> {
    fn carries(&self, expression: &Expression<'_>) -> bool {
        self.owner
            .as_ref()
            .is_some_and(|owner| owner.own.carries_children(expression, self.scoping))
    }

    fn children_attribute(&mut self, attr: &JSXAttribute<'a>, ancestor: Option<Ancestor>) {
        match &attr.value {
            None | Some(JSXAttributeValue::StringLiteral(_)) => {}
            Some(JSXAttributeValue::Element(el)) => {
                self.ancestor = ancestor;
                self.visit_jsx_element(el);
            }
            Some(JSXAttributeValue::Fragment(frag)) => {
                self.ancestor = ancestor;
                self.visit_jsx_fragment(frag);
            }
            Some(JSXAttributeValue::ExpressionContainer(c)) => {
                self.child_expression(&c.expression, c.span.start, ancestor);
            }
        }
    }

    fn child_expression(
        &mut self,
        expression: &JSXExpression<'a>,
        span_start: u32,
        ancestor: Option<Ancestor>,
    ) {
        if let Some(expression) = expression.as_expression() {
            self.value(expression, span_start, ancestor);
        }
    }

    fn children(&mut self, children: &[JSXChild<'a>], ancestor: Option<Ancestor>) {
        for child in children {
            match child {
                JSXChild::Element(el) => {
                    self.ancestor = ancestor;
                    self.visit_jsx_element(el);
                }
                JSXChild::Fragment(frag) => {
                    self.ancestor = ancestor;
                    self.visit_jsx_fragment(frag);
                }
                JSXChild::Text(_) => {}
                JSXChild::ExpressionContainer(c) => {
                    self.child_expression(&c.expression, c.span.start, ancestor);
                }
                JSXChild::Spread(spread) => {
                    if let Some(outer) = ancestor {
                        let item = Item::Unanalyzable(UnanalyzableReason::ChildSpread);
                        self.record(spread.span.start, item, outer);
                    }
                    self.ancestor = None;
                    self.visit_jsx_spread_child(spread);
                }
            }
        }
    }
}
